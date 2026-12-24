// State of the review screen: the game as a move tree (main line from the database,
// variations the user plays on the board), the current node, board orientation and the
// live engine. Chess rules in the UI come from chessops; the stored moves stay authoritative.

import { Chess, castlingSide, normalizeMove, type Position } from "chessops/chess";
import { chessgroundDests } from "chessops/compat";
import { INITIAL_FEN, makeFen, parseFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import type { Move } from "chessops/types";
import { makeUci, parseUci } from "chessops/util";
import { settings } from "./settings.svelte";
import { closingLine, gameNumbers, voiceGame, type CoachId, type Past, type TermNote, type Voiced } from "./coach";
import { BEST_SHOWN, type MoveClass } from "./board/badges";
import { sentences, type Board, type Sentence } from "./explain";
import { inApp, ipc, type EngineLine, type Fact, type FactLine, type GameIdeas, type GameDetail, type LiveEvent, type MoveReview, type StoredReview } from "./ipc";
import type { Score } from "./board/eval";

const PROBLEMS = ["inaccuracy", "mistake", "miss", "blunder"];
/** Half-moves of a better line (the backend searches on when the stored line is shorter). */
export const BETTER_LINE_PLIES = 8;
/** How long the position before the move stands on the board before a line's first move is
 *  played: the board's own animation (160 ms), then a moment to see where the line starts. */
export const LEAD_MS = 480;

export interface Node {
  id: number;
  /** Half-moves from the start position (0 = root). */
  ply: number;
  /** Move that led here (absent at the root), in the engine's UCI notation and in SAN. */
  uci?: string;
  san?: string;
  fen: string;
  parent?: Node;
  children: Node[];
  /** Part of the game as played. */
  main: boolean;
  /** Clock of the side that moved, from the game. */
  clockMs?: number | null;
}

/** A line the user steps through instead of the game: the engine's better line (`best`, B) or the
 *  line of an explanation (`how`, S). Its moves are nodes of their own, never the game's, even
 *  where the line follows the game, and they stay out of the game's tree. */
export interface ShownLine {
  kind: "best" | "how";
  /** The move of the game the line belongs to. */
  move: Node;
  /** The position the line starts from: before the move, or after it (the reply to it). */
  start: Node;
  nodes: Node[];
  /** Index of the move that decides it (`how` only). */
  key: number | null;
  /** The explanation's line this was made from (`how` only). */
  source: FactLine | null;
}

/** A position of the game and what the panel showed there. */
interface Place {
  node: Node;
  tab: "review" | "analysis";
  started: boolean;
}

export interface LiveLine {
  multipv: number;
  /** From White's point of view. */
  score: { kind: "cp" | "mate"; value: number };
  pv: string[];
  san: string[];
}

export function setupPosition(fen: string): Position {
  return Chess.fromSetup(parseFen(fen).unwrap()).unwrap();
}

/** The move in the notation the engine expects (king to g/c-file unless Chess960). */
function engineUci(pos: Position, move: Move, chess960: boolean): string {
  const side = castlingSide(pos, move);
  if (side && !chess960 && "from" in move) {
    const rank = makeUci(move)[1];
    return `${makeUci(move).slice(0, 2)}${side === "h" ? "g" : "c"}${rank}`;
  }
  return makeUci(move);
}

/** Parses a UCI move (either castling notation) for `pos`; `undefined` if illegal. */
function legalMove(pos: Position, uci: string): Move | undefined {
  const parsed = parseUci(uci);
  if (!parsed) return undefined;
  const move = normalizeMove(pos, parsed);
  return pos.isLegal(move) ? move : undefined;
}

let nextId = 1;

/** The move `uci` from `node` as a node that is not in the tree (null if illegal). */
export function moveFrom(node: Node, uci: string, chess960: boolean, promotion?: string): Node | null {
  const pos = setupPosition(node.fen);
  const move = legalMove(pos, promotion ? uci.slice(0, 4) + promotion : uci) ?? legalMove(pos, `${uci.slice(0, 4)}q`);
  if (!move) return null;
  const engine = engineUci(pos, move, chess960);
  const san = makeSan(pos, move);
  pos.play(move);
  return { id: nextId++, ply: node.ply + 1, uci: engine, san, fen: makeFen(pos.toSetup()), parent: node, children: [], main: false };
}

/** Facts that say why a move is a mistake. */
const EXPLAINS = ["allowsMate", "missedMate", "allowsPromotion", "missedPromotion", "losesMaterial", "missedMaterial"];

class ReviewStore {
  // Raw state: nodes point to their parents; changes go through `current` being reassigned.
  detail = $state.raw<GameDetail | null>(null);
  root = $state.raw<Node | null>(null);
  current = $state.raw<Node | null>(null);
  /** The stored analysis of the game (classes, accuracy, engine lines), if any. */
  analysis = $state.raw<StoredReview | null>(null);
  orientation = $state<"white" | "black">("white");
  chess960 = $state(false);
  loading = $state(false);
  error = $state<string | null>(null);

  /** Review tab: the summary until "Start review", then move by move. */
  started = $state(false);
  tab = $state<"review" | "analysis">("review");
  /** Best lines of positions arriving while the game is being analyzed (graph fills in). */
  partial = $state.raw<(EngineLine | null)[]>([]);
  /** Full better lines (UCI) by the ply of the move they replace, fetched when the stored line
   *  is shorter than `BETTER_LINE_PLIES`. */
  betterLines = $state.raw<Record<number, string[]>>({});
  private betterRequested = new Set<number>();
  /** Explanations of the game's inaccuracies, mistakes, misses and blunders, by ply. */
  explanations = $state.raw<Record<number, Fact[]>>({});

  /** Live engine: on while the "Engine lines" section is open. */
  engineOn = $state(false);
  engineName = $state("");
  depth = $state(0);
  lines = $state<LiveLine[]>([]);
  engineError = $state<string | null>(null);
  private searchId = 0;
  private eventsStarted = false;

  /** Opens a game; with `ply` the review starts at that move. */
  async open(id: number, ply: number | null = null) {
    this.loading = true;
    this.error = null;
    this.stopEngine();
    void ipc.analysisPrefer(id);
    try {
      const [detail, stored] = await Promise.all([ipc.gameDetail(id), ipc.gameReview(id)]);
      if (!detail) throw new Error("game not found");
      this.detail = detail;
      this.analysis = stored;
      this.chess960 = detail.game.variant === "chess960";
      this.orientation = detail.game.user_color === "black" ? "black" : "white";
      this.started = false;
      this.tab = "review";
      this.partial = [];
      this.betterLines = {};
      this.betterRequested.clear();
      this.explanations = {};
      this.bestSeen = new Set();
      this.coachPast = null;
      this.ideas = {};
      this.endLine();
      this.left = null;
      this.buildTree(detail);
      if (stored?.review) void this.loadExplanations(id);
      // The summary shows the final position.
      this.current = this.mainline().at(-1) ?? this.root;
      if (ply) this.reviewAt(this.mainline()[ply - 1]);
      // Design checks in a plain browser: `?ply=17` opens the review at that move, `&tab=analysis`.
      if (!inApp && import.meta.env.DEV && typeof location !== "undefined") {
        const params = new URLSearchParams(location.search);
        const ply = params.has("ply") ? Number(params.get("ply")) : null;
        if (ply !== null) {
          this.started = true;
          // `ply=0`: the start position.
          this.go((ply === 0 ? this.root : this.mainline()[ply - 1]) ?? this.current);
        }
        if (params.get("tab") === "analysis") this.tab = "analysis";
      }
    } catch (e) {
      this.error = String(e);
      this.detail = null;
      this.root = this.current = null;
    } finally {
      this.loading = false;
    }
  }

  close() {
    this.stopEngine();
    this.endLine();
    this.left = null;
    void ipc.analysisPrefer(null);
    this.detail = null;
    this.analysis = null;
    this.root = this.current = null;
  }

  /** Reloads the stored analysis (after the background analysis finished this game). */
  async reloadAnalysis() {
    const id = this.detail?.game.id;
    if (id === undefined) return;
    const stored = await ipc.gameReview(id);
    if (this.detail?.game.id === id) {
      this.analysis = stored;
      this.partial = [];
      if (stored?.review) void this.loadExplanations(id);
      if (this.current) void this.ensureBetterLine(this.current);
    }
  }

  // ---------- Summary and review mode ----------

  /** "Start review": move by move from the first move. */
  startReview() {
    this.tab = "review";
    this.started = true;
    this.go(this.mainline()[0]);
  }

  /** Starts the review at a move of the game (graph, class row, key moment). */
  reviewAt(node: Node | null | undefined) {
    if (!node) return;
    this.tab = "review";
    this.started = true;
    this.go(node);
  }

  /** Back to the summary; the board keeps its position. */
  toSummary() {
    // The summary belongs to the game: from a line back to its move.
    if (this.line) this.backToGame();
    this.tab = "review";
    this.started = false;
  }

  // ---------- Explanations ----------

  private async loadExplanations(gameId: number) {
    try {
      const past = (coach: CoachId) => ipc.coachPast(gameId, coach).catch(() => null);
      const [list, ideas, burl, mila] = await Promise.all([ipc.explainMoves(gameId), ipc.moveIdeas(gameId).catch(() => null), past("burl"), past("mila")]);
      if (this.detail?.game.id !== gameId) return;
      this.coachPast = { game: gameId, burl, mila };
      this.explanations = Object.fromEntries((list ?? []).map((x) => [x.ply, x.facts]));
      this.ideas = Object.fromEntries((ideas ?? []).map((x) => [x.ply, x]));
    } catch {
      // Explanations are an extra: the review works without them.
    }
  }

  /** What each move of the game does (and after a mistake the best move and the best reply). */
  ideas = $state.raw<Record<number, GameIdeas>>({});

  /** The facts about a move of the game, main fact first (empty if none). */
  facts(node: Node | null | undefined): Fact[] {
    return node?.main && node.ply > 0 ? (this.explanations[node.ply] ?? []) : [];
  }

  /** What each coach said before, read with the explanations. */
  private coachPast = $state.raw<{ game: number; burl: Past | null; mila: Past | null } | null>(null);

  /** Keeps what the coach says in this game, so that it reads the same when opened again and the
   *  next games take other lines. Called by the review when the voice changes. */
  rememberCoach(): void {
    const { voiced, coachPast: past } = this;
    const coach = voiced?.coach;
    const game = this.detail?.game;
    if (!voiced || !coach || !game?.user_color || past?.game !== game.id) return;
    const before = past[coach];
    if (!before) return;
    const text = (said: Past["said"]) => JSON.stringify(Object.entries(said).map(([ply, ids]) => [Number(ply), [...ids].sort()]));
    if (text(before.said) === text(voiced.lines)) return;
    this.coachPast = { ...past, [coach]: { said: voiced.lines, last: before.last } };
    void ipc.coachRemember(game.id, coach, voiced.lines).catch(() => null);
  }

  /** The game's explanations in the chosen voice (`coach` null: the plain one). Made for the
   *  whole game at once: the order fixes the variants, where a term is explained and which minor
   *  remark is left out. */
  readonly voiced: Voiced | null = $derived.by(() => {
    const moves = this.analysis?.review?.moves;
    const game = this.detail?.game;
    const voice = settings.value.review?.voice;
    if (!moves || !game) return null;
    const facts = this.explanations;
    const coach: CoachId | null = voice === "burl" || voice === "mila" ? voice : null;
    const main = this.root ? this.mainline() : [];
    return voiceGame(game.id, game.user_color, moves, (ply) => facts[ply] ?? [], {
      coach, board: (ply) => this.boardAt(main[ply - 1]), past: coach && this.coachPast?.game === game.id ? this.coachPast[coach] : null,
    });
  });

  /** Where a move of the game was played, so that the explanations name pieces in words. */
  boardAt(node: Node | undefined): Board | null {
    const user = this.detail?.game.user_color ?? null;
    if (!node?.parent || !node.uci) return { user };
    return {
      user, fen: node.parent.fen, uci: node.uci, ply: node.ply, prev: node.parent.san?.includes("x") ? node.parent.uci : undefined,
      best: this.moveReview(node)?.best_uci ?? undefined, ideas: node.main ? (this.ideas[node.ply] ?? null) : null,
      reply: node.main ? this.analysis?.lines[node.ply]?.[0]?.pv : undefined,
    };
  }

  /** The terms Mila explains at a move of the game (none in other voices). */
  termNotes(node: Node | null | undefined): TermNote[] {
    return (node?.main && this.voiced?.notes.get(node.ply)) || [];
  }

  /** The explanation of a move of the game in the chosen voice, main fact first. */
  said(node: Node | null | undefined): Sentence[] {
    const mr = this.moveReview(node);
    if (!node || !mr) return [];
    if (this.voiced && node.main) return this.voiced.said.get(node.ply) ?? [];
    return sentences(this.facts(node), mr.color, mr.class, null, this.boardAt(node));
  }

  /** Whether a move of the game names the engine's best move by itself (arrow, card, legend):
   *  only with Settings → Review "Right away". Else it is seen in its line (B) and nowhere else,
   *  also after the line was looked at. */
  get bestAtOnce(): boolean {
    return settings.value.review?.best_move === "now";
  }

  /** The move of the game B and S are about: the current one, or the one the line belongs to. */
  private asked(): Node | null {
    const node = this.line?.move ?? this.current;
    return node?.main && node.parent ? node : null;
  }

  /** Whether asking for the best move is what matters now: at a mistake whose best move was not
   *  shown yet. Else it is the next mistake. */
  askBest(): boolean {
    const node = this.line?.move ?? this.current;
    const cls = this.moveReview(node)?.class as MoveClass | undefined;
    return !!node && !!cls && PROBLEMS.includes(cls) && this.hasBest(node) && !this.bestAtOnce && !this.bestSeen.has(node.ply);
  }

  /** What is known about a mistake the coach has no words for: the plain sentences. */
  plain(node: Node | null | undefined): Sentence[] {
    const mr = this.moveReview(node);
    if (!node || !mr || !["mistake", "miss", "blunder"].includes(mr.class)) return [];
    // Only what is proven to go wrong explains a mistake: a mate, a promotion or material lost or
    // missed. What a move merely allows, positional remarks and the bare evaluation do not.
    const why = this.facts(node).filter((f) => EXPLAINS.includes(f.kind) && !(f.kind === "losesMaterial" && f.already));
    return why.length ? sentences(why, mr.color, mr.class, null, this.boardAt(node)) : [];
  }

  /** Whether the engine had a better move than this one to show. */
  hasBest(node: Node | null | undefined): boolean {
    const cls = this.moveReview(node)?.class as MoveClass | undefined;
    return !!node && !!cls && BEST_SHOWN.includes(cls) && this.bestLine(node).length > 0;
  }

  /** Plies whose best move was looked at (the main button is then the next mistake). */
  bestSeen = $state.raw<ReadonlySet<number>>(new Set());

  /** Plays the best move instead of the game's (B): the board goes back to the position before
   *  it, then the engine's line follows, one move at a time with Next and Back. */
  showBest(): boolean {
    const move = this.asked();
    if (!move?.parent || !this.hasBest(move)) return false;
    const opened = this.openLine({ kind: "best", move, start: move.parent, key: null, source: null }, this.bestLine(move));
    if (opened) this.bestSeen = new Set([...this.bestSeen, move.ply]);
    // A short stored line is searched on; the moves join the line when they are there.
    if (opened) void this.ensureBetterLine(move, true);
    return opened;
  }

  /** Plays the line of the move's first explanation that has one, from its first move (S). */
  showHow(): boolean {
    const move = this.asked();
    const source = move ? this.said(move).find((x) => x.line)?.line : undefined;
    return !!move && !!source && this.showFactLine(move, source);
  }

  /** The coach's closing line for the overview (null in the standard tone or when your side is
   *  unknown). */
  closing(): { coach: CoachId; text: string } | null {
    const game = this.detail?.game;
    const r = this.analysis?.review;
    const coach = this.voiced?.coach;
    if (!coach || !game || !r) return null;
    const mine = r.players.find((p) => p.color === game.user_color);
    const text = closingLine(game.id, gameNumbers(game.user_color, r.moves, mine?.accuracy ?? null, game.result), coach);
    return text ? { coach, text } : null;
  }

  // ---------- A line instead of the game ----------

  /** The line on the board instead of the game, if any. */
  line = $state.raw<ShownLine | null>(null);
  /** The line's start is shown for a moment, then its first move is played. */
  leading = $state(false);
  private leadTimer: ReturnType<typeof setTimeout> | undefined;

  /** Shows an explanation's line of `move`. It starts before the move (the better line, or why
   *  the move itself works) or after it (the opponent's reply). */
  showFactLine(move: Node, source: FactLine): boolean {
    const start = source.from_ply === move.ply ? move.parent : move;
    return !!start && this.openLine({ kind: "how", move, start, key: source.key, source }, source.uci);
  }

  private openLine(line: Omit<ShownLine, "nodes">, uci: string[]): boolean {
    const nodes = this.lineNodes(line.start, uci);
    if (nodes.length === 0) return false;
    // A line opened from another one still leads back to where the first was opened.
    if (!this.line) this.left = this.place();
    this.endLine();
    this.tab = "review";
    this.started = true;
    this.line = { ...line, nodes };
    if (this.current === line.start) {
      this.step(0);
      return true;
    }
    this.show(line.start);
    this.leading = true;
    this.leadTimer = setTimeout(() => this.step(0), LEAD_MS);
    return true;
  }

  /** The moves `uci` from `start` as nodes outside the tree (as far as they are legal). */
  private lineNodes(start: Node, uci: string[]): Node[] {
    const out: Node[] = [];
    let at = start;
    for (const u of uci) {
      const next = this.newNode(at, u);
      if (!next) break;
      out.push(next);
      at = next;
    }
    return out;
  }

  /** Where the line stands: -1 at its start. */
  lineIndex(): number {
    return this.line && this.current ? this.line.nodes.indexOf(this.current) : -1;
  }

  /** Goes to a move of the line (-1: its start). */
  step(index: number): void {
    const line = this.line;
    if (!line) return;
    this.stopLead();
    const node = index < 0 ? line.start : line.nodes[Math.min(index, line.nodes.length - 1)];
    // A reply line starts at the game's own move: back there, the line is over.
    if (node === line.move) this.backToGame();
    else this.show(node);
  }

  /** Where the game was left for a line or a move of your own: the position and the panel. Kept
   *  as long as you are in that line or variation; null when a variation was entered otherwise
   *  (from the move list). */
  private left: Place | null = null;

  private place(): Place | null {
    return this.current && { node: this.current, tab: this.tab, started: this.started };
  }

  /** "Back to game": to exactly where the game was left, with the panel as it was, whatever was
   *  played since; else to where the variation branched off. */
  backToGame(): void {
    const left = this.left;
    this.go(left?.node ?? this.line?.move ?? this.variationStart()?.parent);
    if (!left) return;
    this.tab = left.tab;
    this.started = left.started;
  }

  /** Esc: ends a line or a variation. False when there is none (Esc then leaves the review). */
  escape(): boolean {
    if (!this.line && !this.variationStart()) return false;
    this.backToGame();
    return true;
  }

  private stopLead(): void {
    clearTimeout(this.leadTimer);
    this.leading = false;
  }

  private endLine(): void {
    this.stopLead();
    this.line = null;
  }

  /** The engine's evaluation of the line, from White's point of view: the one of the position
   *  it starts from, which every move of the line keeps. */
  lineScore(): Score | null {
    return this.line ? this.evalAt(this.line.start) : null;
  }

  // ---------- Stored review ----------

  /** The review of a move of the game (main line only). */
  moveReview(node: Node | null | undefined): MoveReview | null {
    if (!node || !node.main || node.ply === 0) return null;
    return this.analysis?.review?.moves[node.ply - 1] ?? null;
  }

  /** Evaluation of a position of the main line, from White's point of view. */
  evalAt(node: Node | null | undefined): Score | null {
    if (!node || !node.main) return null;
    const line = this.analysis?.lines[node.ply]?.[0] ?? this.partial[node.ply] ?? undefined;
    if (!line) {
      // Final position without lines: mate or a drawn end.
      const pos = setupPosition(node.fen);
      if (pos.isCheckmate()) return { kind: "mate", value: pos.turn === "white" ? -1 : 1, ended: true };
      if (pos.isStalemate() || pos.isInsufficientMaterial()) return { kind: "cp", value: 0 };
      return null;
    }
    const white = node.fen.split(" ")[1] === "w";
    return { kind: line.score.kind, value: white ? line.score.value : -line.score.value };
  }

  /** SAN of an engine line from a node's position. */
  lineSan(node: Node, pv: string[], max = 8): string[] {
    const pos = setupPosition(node.fen);
    const san: string[] = [];
    for (const uci of pv.slice(0, max)) {
      const move = legalMove(pos, uci);
      if (!move) break;
      san.push(makeSan(pos, move));
      pos.play(move);
    }
    return san;
  }

  /** The engine's best line from the position before a move (up to `BETTER_LINE_PLIES`). */
  bestLine(node: Node): string[] {
    if (!node.parent) return [];
    const full = node.main ? this.betterLines[node.ply] : undefined;
    return (full ?? this.analysis?.lines[node.parent.ply]?.[0]?.pv ?? []).slice(0, BETTER_LINE_PLIES);
  }

  /** For a mistake whose stored line is short, asks the backend for the full better line; `any`:
   *  for a move of any class (its line is on the board). */
  private async ensureBetterLine(node: Node, any = false) {
    const gameId = this.detail?.game.id;
    const cls = this.moveReview(node)?.class;
    if (gameId === undefined || !node.parent || !cls || !(any || PROBLEMS.includes(cls))) return;
    const stored = this.analysis?.lines[node.parent.ply]?.[0]?.pv ?? [];
    if (stored.length >= BETTER_LINE_PLIES || this.betterRequested.has(node.ply)) return;
    this.betterRequested.add(node.ply);
    try {
      const line = await ipc.betterLine(gameId, node.ply);
      if (!line || this.detail?.game.id !== gameId) return;
      this.betterLines = { ...this.betterLines, [node.ply]: line };
      this.extendLine(node);
    } catch {
      this.betterRequested.delete(node.ply); // try again next time
    }
  }

  /** Adds the moves found since to the better line on the board; its moves so far stay. */
  private extendLine(move: Node): void {
    const line = this.line;
    if (line?.kind !== "best" || line.move !== move) return;
    const uci = this.bestLine(move);
    if (uci.length <= line.nodes.length || !line.nodes.every((n, i) => n.uci === uci[i])) return;
    const more = this.lineNodes(line.nodes[line.nodes.length - 1], uci.slice(line.nodes.length));
    if (more.length) this.line = { ...line, nodes: [...line.nodes, ...more] };
  }

  /** The game's move the current position belongs to: the current node on the main line, the
   *  move a line belongs to, or the move a variation branches off from. */
  anchorPly(): number {
    if (this.line) return this.line.move.ply;
    let n: Node | undefined = this.current ?? undefined;
    while (n && !n.main) n = n.parent;
    return n?.ply ?? 0;
  }

  /** Whether there is a mistake of the user after the current move (for the button). */
  hasNextMistake(): boolean {
    const user = this.detail?.game.user_color;
    const from = this.anchorPly();
    return (this.analysis?.review?.moves ?? []).some((m) => m.ply > from && PROBLEMS.includes(m.class) && (!user || m.color === user));
  }

  /** Next move of the user (or of either side) with a problem class, after the current one. */
  nextMistake() {
    const moves = this.analysis?.review?.moves;
    if (!moves) return;
    const user = this.detail?.game.user_color;
    const main = this.mainline();
    const from = this.anchorPly();
    const next = moves.find((m) => m.ply > from && PROBLEMS.includes(m.class) && (!user || m.color === user));
    if (next) this.reviewAt(main[next.ply - 1]);
  }

  private buildTree(detail: GameDetail) {
    const fen = detail.initial_fen ?? INITIAL_FEN;
    const root: Node = { id: nextId++, ply: 0, fen, children: [], main: true };
    let node = root;
    const pos = setupPosition(fen);
    for (const m of detail.moves) {
      const move = legalMove(pos, m.uci);
      if (!move) break; // stored games are checked; this only guards against surprises
      const child: Node = {
        id: nextId++,
        ply: node.ply + 1,
        uci: engineUci(pos, move, this.chess960),
        san: m.san,
        fen: "",
        parent: node,
        children: [],
        main: true,
        clockMs: m.clock_ms,
      };
      pos.play(move);
      child.fen = makeFen(pos.toSetup());
      node.children.push(child);
      node = child;
    }
    this.root = root;
    this.current = root;
  }

  /** Position of the current node, for legal moves on the board. */
  position(): Position | null {
    return this.current ? setupPosition(this.current.fen) : null;
  }

  dests() {
    const pos = this.position();
    return pos ? chessgroundDests(pos, { chess960: this.chess960 }) : new Map();
  }

  turn(): "white" | "black" {
    return this.position()?.turn ?? "white";
  }

  inCheck(): boolean {
    return this.position()?.isCheck() ?? false;
  }

  /** The line from the root to the current node and on along first children. */
  path(): Node[] {
    if (!this.current) return [];
    const back: Node[] = [];
    for (let n: Node | undefined = this.current; n; n = n.parent) back.unshift(n);
    let n = this.current;
    while (n.children.length > 0) {
      n = n.children[0];
      back.push(n);
    }
    return back.slice(1);
  }

  /** The main line (the game as played). */
  mainline(): Node[] {
    const out: Node[] = [];
    // Only the game's own moves: a variation may follow the last one.
    let n = this.root?.children.find((c) => c.main);
    while (n) {
      out.push(n);
      n = n.children.find((c) => c.main);
    }
    return out;
  }

  /** First node of the variation a node (the current one) is in, if any. */
  variationStart(node: Node | null = this.current): Node | null {
    let start: Node | null = null;
    for (let n: Node | undefined = node ?? undefined; n && n.parent; n = n.parent) {
      if (!n.main) start = n;
    }
    return start;
  }

  /** Goes to a position of the game or of a variation; a line on the board ends. */
  go(node: Node | null | undefined) {
    if (!node) return;
    if (node.main || this.variationStart(node) !== this.variationStart()) this.left = null;
    this.endLine();
    this.show(node);
  }

  private show(node: Node) {
    this.current = node;
    if (!this.line) void this.ensureBetterLine(node);
    this.analyseCurrent();
  }

  /** Whether there is a move to go on to: in a line only its own moves. */
  hasNext(): boolean {
    return this.line ? this.lineIndex() + 1 < this.line.nodes.length : !!this.current?.children.length;
  }

  hasPrev(): boolean {
    return !!this.line || !!this.current?.parent;
  }

  next() {
    if (!this.hasNext()) return;
    if (this.line) this.step(this.lineIndex() + 1);
    else this.go(this.current?.children[0]);
  }

  /** One move back. In a line: down to its start, and from there back to the game's move. */
  prev() {
    if (!this.line) this.go(this.current?.parent);
    else if (this.lineIndex() < 0) this.backToGame();
    else this.step(this.lineIndex() - 1);
  }

  first() {
    if (this.line) this.step(-1);
    else this.go(this.root);
  }

  last() {
    if (this.line) return this.step(this.line.nodes.length - 1);
    let n = this.current;
    while (n && n.children.length > 0) n = n.children[0];
    this.go(n);
  }

  flip() {
    this.orientation = this.orientation === "white" ? "black" : "white";
  }

  /** The child of `node` for a UCI move: the existing one or a new variation node. */
  private childFor(node: Node, uci: string, promotion?: string): Node | null {
    const child = this.newNode(node, uci, promotion);
    if (!child) return null;
    const existing = node.children.find((c) => c.uci === child.uci);
    if (existing) return existing;
    node.children.push(child);
    return child;
  }

  private newNode(node: Node, uci: string, promotion?: string): Node | null {
    return moveFrom(node, uci, this.chess960, promotion);
  }

  /** A move made on the board: follow the line or an existing child, or start a variation. */
  play(orig: string, dest: string, promotion?: string) {
    const uci = `${orig}${dest}`;
    let node = this.current;
    if (!node) return;
    const left = this.line || !node.main ? this.left : this.place();
    if (this.line) {
      const at = this.lineIndex();
      const next = this.line.nodes[at + 1];
      if (next && this.newNode(node, uci, promotion)?.uci === next.uci) return this.step(at + 1);
      // Your own move leaves the line: its moves so far become part of your variation.
      const { start, nodes } = this.line;
      node = nodes.slice(0, at + 1).reduce<Node | null>((n, x) => (n && x.uci ? this.childFor(n, x.uci) : null), start);
      if (!node) return;
    }
    const child = this.childFor(node, uci, promotion);
    if (!child) return;
    this.go(child);
    if (!child.main) this.left = left;
  }

  /** Removes the variation the current node is in and returns to where it branched off. */
  deleteVariation() {
    const start = this.variationStart();
    if (!start?.parent) return;
    const parent = start.parent;
    parent.children = parent.children.filter((c) => c !== start);
    this.go(parent);
  }

  /** Clock of each side at the current node: the last clock either side reported. */
  clocks(): { white: number | null; black: number | null } {
    const out: { white: number | null; black: number | null } = { white: null, black: null };
    const startBlack = (this.root?.fen.split(" ")[1] ?? "w") === "b";
    for (let n: Node | undefined = this.current ?? undefined; n && n.parent; n = n.parent) {
      if (!n.main || n.clockMs == null) continue;
      const whiteMoved = (n.ply % 2 === 1) !== startBlack;
      const side = whiteMoved ? "white" : "black";
      if (out[side] === null) out[side] = n.clockMs;
    }
    return out;
  }

  // ---------- Live engine ----------

  startEvents() {
    if (this.eventsStarted) return;
    this.eventsStarted = true;
    void ipc.onLive((e) => this.onLive(e));
    void ipc.onAnalysisDone((gameId) => {
      if (gameId === this.detail?.game.id) void this.reloadAnalysis();
    });
    void ipc.onAnalysisPosition((e) => {
      if (e.game_id !== this.detail?.game.id || this.analysis?.review) return;
      const next = this.partial.slice();
      next[e.ply] = e.line;
      this.partial = next;
    });
  }

  setEngine(on: boolean) {
    this.engineOn = on;
    if (on) this.analyseCurrent();
    else this.stopEngine();
  }

  stopEngine() {
    this.searchId++;
    this.lines = [];
    this.depth = 0;
    void ipc.liveStop();
  }

  private analyseCurrent() {
    if (!this.engineOn || !this.current || !this.root) return;
    const id = ++this.searchId;
    this.lines = [];
    this.depth = 0;
    this.engineError = null;
    const moves: string[] = [];
    for (let n: Node | undefined = this.current; n && n.uci; n = n.parent) moves.unshift(n.uci);
    const fen = this.root.fen === INITIAL_FEN ? null : this.root.fen;
    void ipc.liveAnalyse(id, fen, moves, 3, this.chess960).catch((e) => (this.engineError = String(e)));
  }

  private onLive(e: LiveEvent) {
    if (e.id !== this.searchId || !this.current) return;
    if (e.kind === "error") {
      this.engineError = e.message;
      return;
    }
    if (e.kind !== "lines") return;
    const pos = setupPosition(this.current.fen);
    const white = pos.turn === "white";
    this.engineName = e.engine;
    this.depth = e.depth;
    this.lines = e.lines.map((l) => {
      const san: string[] = [];
      const p = pos.clone();
      for (const uci of l.pv) {
        const move = legalMove(p, uci);
        if (!move) break;
        san.push(makeSan(p, move));
        p.play(move);
      }
      const value = white ? l.score.value : -l.score.value;
      return { multipv: l.multipv, score: { kind: l.score.kind, value }, pv: l.pv, san };
    });
  }
}

export const review = new ReviewStore();
