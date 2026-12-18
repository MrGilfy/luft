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
import { closingLine, gameNumbers, voiceGame, type CoachId, type TermNote, type Voiced } from "./coach";
import { sentences, type Sentence } from "./explain";
import { inApp, ipc, type EngineLine, type Fact, type FactLine, type GameDetail, type LiveEvent, type MoveReview, type RetryResult, type StoredReview } from "./ipc";
import type { Score } from "./board/eval";

const PROBLEMS = ["inaccuracy", "mistake", "miss", "blunder"];
/** Half-moves of a better line (the backend searches on when the stored line is shorter). */
export const BETTER_LINE_PLIES = 8;

export interface Retry {
  /** The mistake being retried (main line). */
  mistake: Node;
  /** The move the user tried, while it is checked or after. */
  tried: Node | null;
  pending: boolean;
  result: RetryResult | null;
  error: string | null;
}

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

export interface LiveLine {
  multipv: number;
  /** From White's point of view. */
  score: { kind: "cp" | "mate"; value: number };
  pv: string[];
  san: string[];
}

function setupPosition(fen: string): Position {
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
      this.factLine = null;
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
    this.retry = null;
    this.stopEngine();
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
    this.retry = null;
    this.betterFor = null;
    this.factLine = null;
    this.started = false;
  }

  // ---------- Explanations ----------

  private async loadExplanations(gameId: number) {
    try {
      const list = await ipc.explainMoves(gameId);
      if (this.detail?.game.id === gameId) this.explanations = Object.fromEntries((list ?? []).map((x) => [x.ply, x.facts]));
    } catch {
      // Explanations are an extra: the review works without them.
    }
  }

  /** The facts about a move of the game, main fact first (empty if none). */
  facts(node: Node | null | undefined): Fact[] {
    return node?.main && node.ply > 0 ? (this.explanations[node.ply] ?? []) : [];
  }

  /** The coach's words for the game when a coach is the voice of the explanations; null in the
   *  standard tone. Made for the whole game at once: the order fixes the variants and where a
   *  term is explained. */
  readonly voiced: Voiced | null = $derived.by(() => {
    const moves = this.analysis?.review?.moves;
    const game = this.detail?.game;
    const voice = settings.value.review?.voice;
    if ((voice !== "burl" && voice !== "mila") || !moves || !game) return null;
    const facts = this.explanations;
    const coach: CoachId = voice;
    return voiceGame(game.id, game.user_color, moves, (ply) => facts[ply] ?? [], { coach, better: (ply) => this.betterSan(ply) });
  });

  /** The engine's better move instead of the game's move at `ply` (SAN), for Mila's words. */
  private betterSan(ply: number): string | null {
    const node = this.root ? this.mainline()[ply - 1] : undefined;
    if (!node?.parent) return null;
    return this.lineSan(node.parent, this.bestLine(node), 1)[0] ?? null;
  }

  /** The terms Mila explains at a move of the game (none in other voices). */
  termNotes(node: Node | null | undefined): TermNote[] {
    return (node?.main && this.voiced?.notes.get(node.ply)) || [];
  }

  /** The explanation of a move of the game in the chosen voice, main fact first. */
  said(node: Node | null | undefined): Sentence[] {
    const mr = this.moveReview(node);
    if (!node || !mr) return [];
    return this.voiced?.said.get(node.ply) ?? sentences(this.facts(node), mr.color, mr.class);
  }

  /** The coach's rare word after a good move of yours (null if none, or in the standard tone). */
  quietWord(node: Node | null | undefined): string | null {
    return (node?.main && this.voiced?.quiet.get(node.ply)) || null;
  }

  /** The coach's closing line for the overview (null in the standard tone or when your side is
   *  unknown). */
  closing(): { coach: CoachId; text: string } | null {
    const game = this.detail?.game;
    const r = this.analysis?.review;
    if (!this.voiced || !game || !r) return null;
    const mine = r.players.find((p) => p.color === game.user_color);
    const text = closingLine(game.id, gameNumbers(game.user_color, r.moves, mine?.accuracy ?? null, game.result), this.voiced.coach);
    return text ? { coach: this.voiced.coach, text } : null;
  }

  /** A line of an explanation the user steps through: the move it explains and its nodes. */
  /** `line`: the moves shown; `source`: the fact's line as the explanation gave it. */
  factLine = $state.raw<{ mistake: Node; line: FactLine; source: FactLine; nodes: Node[] } | null>(null);

  /** Shows a line of an explanation of `mistake` at move `index`. The line starts before the
   *  move (the better line) or after it (the opponent's reply); ← and → then follow it, also
   *  where it is the game's own continuation. A line that starts with the move itself (why a
   *  good move works) is shown as the line after it. */
  showFactLine(mistake: Node, line: FactLine, index: number, source: FactLine = line): void {
    if (line.from_ply === mistake.ply && mistake.parent && this.childFor(mistake.parent, line.uci[0]) === mistake) {
      if (index === 0) return this.go(mistake);
      const after = { ...line, from_ply: line.from_ply + 1, san: line.san.slice(1), uci: line.uci.slice(1), key: line.key - 1, motif: line.motif == null ? null : line.motif - 1 };
      return this.showFactLine(mistake, after, index - 1, source);
    }
    const start = line.from_ply === mistake.ply ? mistake.parent : mistake;
    const nodes: Node[] = [];
    let at = start;
    for (const uci of line.uci) {
      if (!at) break;
      const next = this.childFor(at, uci);
      if (!next) break;
      nodes.push(next);
      at = next;
    }
    if (nodes.length === 0) return;
    this.tab = "review";
    this.started = true;
    this.betterFor = null;
    this.factLine = { mistake, line, source, nodes };
    this.go(nodes[Math.min(index, nodes.length - 1)]);
  }

  /** Whether the current node is on the explanation line being shown. */
  onFactLine(): boolean {
    return !!this.factLine && !!this.current && this.factLine.nodes.includes(this.current);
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

  /** For a mistake whose stored line is short, asks the backend for the full better line. */
  private async ensureBetterLine(node: Node) {
    const gameId = this.detail?.game.id;
    const cls = this.moveReview(node)?.class;
    if (gameId === undefined || !node.parent || !cls || !PROBLEMS.includes(cls)) return;
    const stored = this.analysis?.lines[node.parent.ply]?.[0]?.pv ?? [];
    if (stored.length >= BETTER_LINE_PLIES || this.betterRequested.has(node.ply)) return;
    this.betterRequested.add(node.ply);
    try {
      const line = await ipc.betterLine(gameId, node.ply);
      if (line && this.detail?.game.id === gameId) this.betterLines = { ...this.betterLines, [node.ply]: line };
    } catch {
      this.betterRequested.delete(node.ply); // try again next time
    }
  }

  /** Retry mode: find a better move than a mistake. */
  retry = $state.raw<Retry | null>(null);

  /** Starts a retry of the current move (a mistake of the main line). */
  startRetry() {
    const mistake = this.current;
    const cls = this.moveReview(mistake)?.class;
    if (!mistake?.parent || !cls || !PROBLEMS.includes(cls)) return;
    this.tab = "review";
    this.started = true;
    this.betterFor = null;
    this.retry = { mistake, tried: null, pending: false, result: null, error: null };
    this.current = mistake.parent;
  }

  /** Back to the position before the mistake for another try. */
  retryAgain() {
    if (!this.retry) return;
    this.retry = { ...this.retry, tried: null, result: null, error: null };
    this.current = this.retry.mistake.parent ?? this.current;
  }

  endRetry() {
    const mistake = this.retry?.mistake;
    this.retry = null;
    if (mistake) this.go(mistake);
  }

  private async checkRetry(tried: Node) {
    const retry = this.retry;
    const gameId = this.detail?.game.id;
    if (!retry || gameId === undefined || !tried.uci) return;
    this.retry = { ...retry, tried, pending: true, result: null, error: null };
    this.current = tried;
    try {
      const result = await ipc.retryCheck(gameId, retry.mistake.ply, tried.uci);
      if (this.retry?.tried === tried) this.retry = { ...this.retry, pending: false, result };
    } catch (e) {
      if (this.retry?.tried === tried) this.retry = { ...this.retry, pending: false, error: String(e) };
    }
  }

  /** The move this better line replaces, while the user steps through it. */
  betterFor = $state.raw<Node | null>(null);

  /** The engine's better line instead of `mistake`, as variation nodes (created on first use). */
  betterLineNodes(mistake: Node): Node[] {
    const out: Node[] = [];
    let at = mistake.parent;
    for (const uci of this.bestLine(mistake)) {
      if (!at) break;
      const next = this.childFor(at, uci);
      if (!next) break;
      out.push(next);
      at = next;
    }
    return out;
  }

  /** Steps into the better line instead of the current (or remembered) mistake, at move `index`
   *  (0 = the better move itself); ← / → then walk through it move by move. */
  showBetterLine(index = 0) {
    const mistake = this.betterFor ?? (this.current?.main ? this.current : null);
    if (!mistake?.parent) return;
    const nodes = this.betterLineNodes(mistake);
    if (nodes.length === 0) return;
    this.tab = "review";
    this.started = true;
    this.factLine = null;
    this.go(nodes[Math.min(index, nodes.length - 1)]);
    this.betterFor = mistake;
  }
  /** The game's move the current position belongs to: the current node on the main line, the
   *  move a better line replaces, or the move a variation branches off from. */
  anchorPly(): number {
    if (this.factLine) return this.factLine.mistake.ply;
    if (this.betterFor) return this.betterFor.ply;
    if (this.retry) return this.retry.mistake.ply;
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
  line(): Node[] {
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
    let n = this.root;
    while (n && n.children.length > 0) {
      n = n.children[0];
      out.push(n);
    }
    return out;
  }

  /** First node of the variation the current node is in, if any. */
  variationStart(): Node | null {
    let start: Node | null = null;
    for (let n: Node | undefined = this.current ?? undefined; n && n.parent; n = n.parent) {
      if (!n.main) start = n;
    }
    return start;
  }

  go(node: Node | null | undefined) {
    if (!node) return;
    this.current = node;
    if (node.main) this.betterFor = null;
    // Leaving an explanation line (its start, the move explained, is still part of it).
    if (this.factLine && !this.factLine.nodes.includes(node)) this.factLine = null;
    // Navigating away ends a retry.
    if (this.retry && node !== this.retry.mistake.parent && node !== this.retry.tried) this.retry = null;
    void this.ensureBetterLine(node);
    this.analyseCurrent();
  }

  next() {
    // On an explanation line, follow the line (it may leave the game's moves).
    const line = this.factLine;
    if (line && this.current) {
      const at = line.nodes.indexOf(this.current);
      if (at >= 0) {
        if (at + 1 < line.nodes.length) this.go(line.nodes[at + 1]);
        return;
      }
    }
    this.go(this.current?.children[0]);
  }

  prev() {
    const line = this.factLine;
    if (line && this.current === line.nodes[0]) {
      // Back from the first move of the line: to the move it explains.
      this.go(line.mistake);
      return;
    }
    this.go(this.current?.parent);
  }

  first() {
    this.go(this.root);
  }

  last() {
    let n = this.current;
    while (n && n.children.length > 0) n = n.children[0];
    this.go(n);
  }

  flip() {
    this.orientation = this.orientation === "white" ? "black" : "white";
  }

  /** The child of `node` for a UCI move: the existing one or a new variation node. */
  private childFor(node: Node, uci: string, promotion?: string): Node | null {
    const pos = setupPosition(node.fen);
    const move = legalMove(pos, promotion ? uci.slice(0, 4) + promotion : uci) ?? legalMove(pos, `${uci.slice(0, 4)}q`);
    if (!move) return null;
    const engine = engineUci(pos, move, this.chess960);
    const existing = node.children.find((c) => c.uci === engine);
    if (existing) return existing;
    const san = makeSan(pos, move);
    pos.play(move);
    const child: Node = { id: nextId++, ply: node.ply + 1, uci: engine, san, fen: makeFen(pos.toSetup()), parent: node, children: [], main: false };
    node.children.push(child);
    return child;
  }

  /** A move made on the board: follow an existing child or start a variation. */
  play(orig: string, dest: string, promotion?: string) {
    const node = this.current;
    if (!node) return;
    const child = this.childFor(node, `${orig}${dest}`, promotion);
    if (!child) return;
    if (this.retry && node === this.retry.mistake.parent && !this.retry.pending) void this.checkRetry(child);
    else this.go(child);
  }

  /** Removes the variation the current node is in and returns to where it branched off. */
  deleteVariation() {
    const start = this.variationStart();
    if (!start?.parent) return;
    const parent = start.parent;
    parent.children = parent.children.filter((c) => c !== start);
    this.go(parent);
  }

  backToMainline() {
    this.go(this.variationStart()?.parent);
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
