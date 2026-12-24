// Move explanations: short, spoken sentences from the facts the backend proves (luft-core
// `explain`), in plain words: at most two
// sentences a move, no move notation at all, pieces and ideas in words ("your knight", "their left
// rook", "a piece", "their knight can attack your king and queen at once"). The lines live in the
// message catalog: `m.explain.plain` for the plain voice, `m.coaches.<id>` for a coach, which a
// `Voicing` picks. A sentence keeps the fact's line, which the review can show on the board
// ("Show how").

import { Chess, normalizeMove } from "chessops/chess";
import { parseFen } from "chessops/fen";
import { parseSquare, parseUci } from "chessops/util";
import type { Does, Fact, FactLine, GameIdeas, Hint, LiveScore, Motif, PieceAt, Side, Trade } from "./ipc";
import type { Idea } from "./lesson";
import { fmt, m } from "./i18n";

/** Part of a sentence: text, or a chess term a coach explains (`term`, the text all the same). */
export type Segment = { text: string; term?: string };

export interface Sentence {
  segments: Segment[];
  /** The line the fact is about, which "Show how" plays on the board (null when there is none). */
  line: FactLine | null;
  /** A positional remark: shown as less certain. */
  unsure?: boolean;
  /** Said in a coach's voice: one of the coach's lines was used. */
  coach?: boolean;
  /** What a quiet move of yours does, but nothing pressing (it develops a piece, takes space …):
   *  a coach may leave it out right after a move it spoke about. */
  weak?: boolean;
  /** A coach's line: the same fact in the plain voice's words, used where the coach's longer
   *  wording leaves no room for another explanation. */
  plain?: string;
  /** Mila's idea of the better move: said only where there is room after the explanations. */
  hint?: boolean;
  /** In the coach's own words (not the plain wording a coach falls back on). */
  voiced?: boolean;
  /** Which written line it is, in a coach's voice: kept with the game. */
  id?: string;
}

/** A voice for the explanations: picks the line for a key of `m.explain.plain` (such as
 *  `hanging` or `hedge.kingCover`), one of the plain lines or a coach's, and says whose it is. */
export interface Voicing {
  pick(key: string, plain: readonly string[]): Picked | null;
  /** A quip or judgement to add to an explanation (`good`, `praise` after a move rated Excellent
   *  or better, or how much a mistake costs: `worse`, `winSlips` …), or null: never said alone. */
  tail?(key: string): string | null;
  /** Whether the coach speaks at all (your side is known); its explanations are then its own. */
  speaking?(): boolean;
  /** One of several wordings of the same explanation, the next one each time in a game: the
   *  coach's own for the first of `keys` it has (`coach` true), else the plain `lines`. */
  vary?(keys: readonly string[], lines: readonly string[]): Picked;
}

/** A line a voice picked. No line (null): the coach has said all it has for this in the game. */
export interface Picked {
  template: string;
  coach: boolean;
  id?: string;
}

/** Where a move was played, so that pieces can be named in words. All optional: without a
 *  position a piece is named by its kind alone ("your knight"). */
export interface Board {
  /** Your side; null when unknown (then "White's knight"). */
  user: Side | null;
  /** The position before the move (FEN). */
  fen?: string;
  /** The move played (UCI). */
  uci?: string;
  /** The ply of the move (1 for White's first move). */
  ply?: number;
  /** The move before it (UCI) when it captured, to tell a recapture. */
  prev?: string;
  /** The engine's best move instead (UCI), for Mila's hints. */
  best?: string;
  /** What the move does, and after a mistake what the best move and the best reply would do. */
  ideas?: GameIdeas | null;
  /** The engine's line after the move (UCI), the best reply first. */
  reply?: readonly string[];
  /** What a coach's own line covers and these sentences leave out: what the reply does, what the
   *  better move would have done, what the move itself does, that a capture was greedy. */
  covered?: { reply?: boolean; best?: boolean; played?: boolean; grab?: boolean };
}

/** Squares the board marks for a fact: the piece lost or won, and the piece that does it. */
export interface FactSquares {
  target: string | null;
  by: string | null;
}

const worth: Record<string, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 100 };
const cheaper = (by: PieceAt, piece: PieceAt) => worth[by.piece] < worth[piece.piece];
const same = (a: PieceAt, b: PieceAt) => a.square === b.square && a.piece === b.piece;
const kindOf = (p: PieceAt) => m.explain.pieces[p.piece];

// ---------- Positions ----------

export function setup(fen: string | undefined): Chess | null {
  if (!fen) return null;
  const parsed = parseFen(fen);
  if (parsed.isErr) return null;
  const pos = Chess.fromSetup(parsed.value);
  return pos.isOk ? pos.value : null;
}

/** The position after a move given in UCI, or null when it is not legal there. */
export function played(pos: Chess | null, uci: string | undefined): Chess | null {
  const parsed = uci ? parseUci(uci) : undefined;
  if (!pos || !parsed) return null;
  const move = normalizeMove(pos, parsed);
  if (!pos.isLegal(move)) return null;
  const next = pos.clone();
  next.play(move);
  return next;
}

/** The positions of a fact's line, from where it starts: before the move (instead of it) or after. */
function linePositions(line: FactLine | null, before: Chess | null, after: Chess | null, ply: number | undefined): Chess[] {
  if (!line) return [];
  const start = ply === undefined ? (played(after, line.uci[0]) ? after : before) : line.from_ply === ply ? before : after;
  const out: Chess[] = [];
  let at = start;
  for (const uci of line.uci) {
    at = played(at, uci);
    if (!at) break;
    out.push(at);
  }
  return out;
}

// ---------- Naming ----------

/** Names pieces in words for one fact: looks for each piece first after the move, then along
 *  the fact's line, then before the move. */
class Namer {
  constructor(
    private readonly board: Board | null,
    private readonly positions: Chess[],
  ) {}

  /** For a fact: after the move, along its line, before the move. */
  static forLine(board: Board | null, before: Chess | null, after: Chess | null, line: FactLine | null): Namer {
    return new Namer(board, [after, ...linePositions(line, before, after, board?.ply), before].filter((p): p is Chess => p !== null));
  }

  owner(color: Side): string {
    const t = m.explain.name;
    const user = this.board?.user;
    if (user) return color === user ? t.your : t.their;
    return color === "white" ? t.white : t.black;
  }

  /** "your knight", "their left rook", "the pawn in front of your king", "your pawn on e5". */
  piece(p: PieceAt): string {
    const t = m.explain.name;
    const owner = this.owner(p.color);
    const kind = kindOf(p);
    const sq = parseSquare(p.square);
    const pos = sq === undefined ? undefined : this.positions.find((x) => {
      const there = x.board.get(sq);
      return there?.role === p.piece && there.color === p.color;
    });
    if (!pos || sq === undefined) return fmt(t.plain, { owner, piece: kind });
    const all = [...pos.board.pieces(p.color, p.piece)];
    if (all.length <= 1) return fmt(t.plain, { owner, piece: kind });
    const file = (s: number) => s & 7;
    const rank = (s: number) => s >> 3;
    if (p.piece === "pawn") {
      const centre = all.filter((s) => file(s) === 3 || file(s) === 4);
      if ((file(sq) === 3 || file(sq) === 4) && centre.length === 1) return fmt(t.middle, { owner });
      const king = pos.board.kingOf(p.color);
      const ahead = p.color === "white" ? 1 : -1;
      if (king !== undefined && file(king) === file(sq) && rank(sq) - rank(king) === ahead) return fmt(t.kingFront, { owner });
      const edge = all.filter((s) => file(s) === 0 || file(s) === 7);
      if ((file(sq) === 0 || file(sq) === 7) && edge.length === 1) return fmt(t.edge, { owner });
      const advance = (s: number) => (p.color === "white" ? rank(s) : 7 - rank(s));
      const most = Math.max(...all.map(advance));
      if (advance(sq) === most && all.filter((s) => advance(s) === most).length === 1) return fmt(t.front, { owner });
      return fmt(t.on, { owner, piece: kind, square: p.square });
    }
    // Two or more of a kind: by the square (no left and right).
    return fmt(t.on, { owner, piece: kind, square: p.square });
  }

  /** Several pieces: "your king and queen", "your king and two rooks"; each named when they
   *  are not all of one side. */
  pieces(list: PieceAt[]): string {
    const t = m.explain.name;
    if (!list.length) return "";
    const sorted = [...list].sort((a, b) => worth[b.piece] - worth[a.piece]);
    if (new Set(sorted.map((p) => p.color)).size > 1) return and(sorted.map((p) => this.piece(p)));
    const counts = new Map<PieceAt["piece"], number>();
    for (const p of sorted) counts.set(p.piece, (counts.get(p.piece) ?? 0) + 1);
    const kinds = [...counts].map(([piece, n]) => (n === 1 ? m.explain.pieces[piece] : `${number(n)} ${m.explain.piecesPlural[piece]}`));
    return fmt(t.kinds, { owner: this.owner(sorted[0].color), pieces: and(kinds) });
  }
}

/** "a, b and c" */
function and(items: string[]): string {
  if (items.length < 2) return items[0] ?? "";
  const head = items.slice(0, -1).reduce((a, b) => fmt(m.explain.name.list, { a, b }));
  return fmt(m.explain.andList, { a: head, b: items[items.length - 1] });
}

/** "two", "twelve", "15". */
function number(n: number): string {
  return m.explain.numbers[n] ?? String(n);
}

/** "one move", "three moves". */
function moves(n: number): string {
  return n === 1 ? m.explain.moves.one : fmt(m.explain.moves.more, { n: number(n) });
}

// ---------- Material ----------

/** Material a fact names: the amount on balance, the trade behind it, the key piece. */
type Material = { amount: number; trade: Trade | null; piece: PieceAt };

/** An amount in words: "a pawn", "a piece", "a rook and a pawn", "a lot of material". */
function amount(n: number): string {
  const a = m.explain.amount;
  if (n <= 1) return a.one;
  if (n === 2) return a.two;
  if (n === 3) return a.piece;
  if (n === 4) return a.pieceAndPawn;
  if (n === 5) return a.rook;
  if (n === 6) return a.rookAndPawn;
  if (n < 9) return a.lot;
  return a.queen;
}

/** Material in words: the one piece itself ("your bishop"), a one-for-one trade ("a rook for a
 *  bishop"), else the amount. `name` names the one piece; without it "the bishop". */
function material(f: Material, name?: (p: PieceAt) => string): string {
  const a = m.explain.amount;
  const tr = f.trade;
  if (tr && tr.won.length === 1 && !tr.gave.length) return name ? name(tr.won[0]) : fmt(m.explain.the, { piece: kindOf(tr.won[0]) });
  if (tr && tr.won.length === 1 && tr.gave.length === 1 && tr.won[0].piece !== tr.gave[0].piece) {
    return fmt(a.trade, { won: fmt(a.a, { piece: kindOf(tr.won[0]) }), gave: fmt(a.a, { piece: kindOf(tr.gave[0]) }) });
  }
  return amount(f.amount);
}

// ---------- Tactics in words ----------

/** A tactic as a clause: `can` where it is allowed or missed, `does` where it is played. */
function motifWords(motif: Motif, n: Namer, form: "can" | "does"): string {
  const t = m.explain.motifs;
  switch (motif.kind) {
    case "fork":
      return fmt(t.fork[form], { by: n.piece(motif.by), targets: n.pieces(motif.targets) });
    case "skewer":
      return fmt(t.skewer[form], { by: n.piece(motif.by), front: n.piece(motif.front), behind: n.piece(motif.behind) });
    case "pin":
      return fmt(t.pin[form], { pinned: n.piece(motif.pinned), behind: n.piece(motif.behind) });
    case "discoveredAttack":
      return motif.check ? fmt(t.discoveredCheck[form], { by: n.piece(motif.by) }) : fmt(t.discoveredAttack[form], { by: n.piece(motif.by), target: n.piece(motif.target) });
    case "removesDefender":
      return fmt((motif.lured ? t.deflection : t.removesDefender)[form], { defender: n.piece(motif.defender), target: n.piece(motif.target) });
    case "threat":
      return fmt(t.threat[form], { by: n.piece(motif.by), targets: n.pieces(motif.targets) });
    case "pinBreaks":
      return fmt(t.pinBreaks[form], { pinned: n.piece(motif.pinned), target: n.piece(motif.target) });
    case "trapped":
      return fmt(t.trapped[form], { piece: n.piece(motif.piece) });
    case "hanging":
      return n.piece(motif.piece);
  }
}

// ---------- Sentences ----------

/** Capitalizes the first letter of every sentence in a text. */
function sentenceCase(text: string): string {
  return text.replace(/(^|[.!?]\s+)([a-z])/g, (_, before: string, letter: string) => before + letter.toUpperCase());
}

/** The line templates of the plain voice for a key such as `hanging` or `hedge.kingCover`. */
function plainLines(key: string): readonly string[] {
  const found = key.split(".").reduce<unknown>((t, k) => (t as Record<string, unknown> | undefined)?.[k], m.explain.plain);
  return Array.isArray(found) ? found : [];
}

/** Pawns from the mover's point of view; a mate counts as a hundred. */
function pawns(s: LiveScore, mover: Side): number {
  const v = s.kind === "mate" ? Math.sign(s.value) * 100 : s.value / 100;
  return mover === "white" ? v : -v;
}

/** How much a move without a proven tactic costs: the key of a coach's quip added to the
 *  explanation (`tails`), and of the review's short summary. Never a sentence of its own. */
type EvalKey = "unpunished" | "stillWinning" | "winSlips" | "nowLosing" | "advantageGone" | "worse" | "worseBig";

function evalKey(f: Extract<Fact, { kind: "evalSwing" }>, mover: Side, cls: string): EvalKey {
  if (cls === "miss") return "unpunished";
  const best = pawns(f.best, mover);
  const now = pawns(f.played, mover);
  if (best >= 2 && now >= 2) return "stillWinning";
  if (best >= 2 && now < 1) return "winSlips";
  if (now <= -2 && best > -1) return "nowLosing";
  if (best >= 0.7 && now < 0.3) return "advantageGone";
  return cls === "mistake" || cls === "blunder" ? "worseBig" : "worse";
}

/** The piece a move captured ("that pawn"), unless it took back on the square the move before
 *  captured on; null when it captured nothing. */
function grabbed(board: Board | null, before: Chess | null): string | null {
  const uci = board?.uci;
  const to = uci ? parseSquare(uci.slice(2, 4)) : undefined;
  if (!before || to === undefined || board?.prev?.slice(2, 4) === uci?.slice(2, 4)) return null;
  const taken = before.board.get(to);
  if (!taken || taken.color === before.turn) return null;
  return fmt(m.explain.name.taken, { piece: m.explain.pieces[taken.role] });
}

/** The sentences for a move's facts, main fact first, at most two sentences in all.
 *  `mover`: the side that played the move; `voice`: a coach's voice, the plain voice
 *  without one; `board`: where it was played, so that pieces are named in words. */
export function sentences(facts: Fact[], mover: Side, cls: string, voice: Voicing | null = null, board: Board | null = null): Sentence[] {
  return fitTwo(compose(facts, mover, cls, voice, board));
}

/** Everything there is to say about a move, before it is cut to two sentences: the explanations
 *  in order, and a quip for the end. */
export interface Composed {
  items: Sentence[];
  tail: string | null;
}

export function compose(facts: Fact[], mover: Side, cls: string, voice: Voicing | null = null, board: Board | null = null): Composed {
  const before = setup(board?.fen);
  const after = played(before, board?.uci);
  const namer = (line: FactLine | null) => Namer.forLine(board, before, after, line);
  const say = (key: string, values: Record<string, string>, line: FactLine | null, unsure = false): Sentence | null => {
    const plain = plainLines(key);
    const picked: Picked | null = voice ? voice.pick(key, plain) : { template: plain[0] ?? key, coach: false };
    if (!picked) return null;
    const s: Sentence = { segments: [{ text: sentenceCase(fmt(picked.template, values)) }], line };
    if (unsure) s.unsure = true;
    if (voice) s.coach = picked.coach;
    if (picked.id) s.id = picked.id;
    if (picked.coach) s.voiced = true;
    if (picked.coach && plain[0]) s.plain = sentenceCase(fmt(plain[0], values));
    return s;
  };
  const vary: Vary = (keys, lines) => voice?.vary?.(keys, lines) ?? { template: lines[0], coach: false };
  const out: Sentence[] = [];
  const speaks = voice?.speaking?.() ?? false;
  const own = (text: string, voiced = false, id?: string): Sentence =>
    voice ? { segments: [{ text }], line: null, coach: speaks, ...(voiced ? { voiced } : {}), ...(id ? { id } : {}) } : { segments: [{ text }], line: null };
  let tail: string | null = null;
  if (cls === "brilliant" || cls === "great") {
    for (let i = 0; i < facts.length; i++) {
      const f = facts[i];
      if (f.kind === "sacrifice") {
        const next = facts[i + 1];
        const n = namer(f.line);
        const g = m.explain.gain;
        const gain =
          next?.kind === "mates" ? g.mate
          : next?.kind === "draws" ? g.draw
          : next?.kind === "promotes" ? g.queen
          : next?.kind === "winsMaterial" ? material(next, (p) => namer(next.line).piece(p))
          : g.attack;
        if (next && ["mates", "draws", "promotes", "winsMaterial", "evalSwing", "onlyMove"].includes(next.kind)) i++;
        const s = say("sacrifice", { piece: n.piece(f.piece), gain }, f.line);
        if (s) out.push(s);
        continue;
      }
      const s = goodSentence(f, namer, say);
      if (s) out.push(s);
    }
  } else if (PROBLEMS.includes(cls)) {
    facts.forEach((f, i) => {
      const s = problemSentence(f, i, cls, namer, say, board, before, after);
      if (s) out.push(s);
    });
    // No tactic found: say what is different now, that is what the other side's best
    // reply does, and what the better move would have done, without naming either move; told
    // from your side.
    if (!facts.some((f) => f.kind !== "evalSwing" && f.kind !== "positional")) {
      const ideas = board?.ideas;
      const side: Perspective = !board?.user ? "either" : board.user === mover ? "you" : "them";
      const told = [
        ideas?.reply && after && !board?.covered?.reply ? nowSentence(ideas.reply, board, after, side, vary) : null,
        ideas?.best && before && !board?.covered?.best ? insteadSentence(ideas.best, board, before, mover, side, vary) : null,
      ].filter((x): x is Said => x !== null);
      const hedges = out.filter((s) => s.unsure);
      const rest = out.filter((s) => !s.unsure);
      out.length = 0;
      out.push(...rest, ...told.map((x) => own(x.text, x.coach, x.id)), ...hedges);
      const swing = facts.find((f): f is Extract<Fact, { kind: "evalSwing" }> => f.kind === "evalSwing");
      if (told.length) tail = voice?.tail?.(swing ? evalKey(swing, mover, cls) : cls === "miss" ? "unpunished" : "worse") ?? null;
    }
  }
  // A good move of yours without a fact: what it does, if a fact says it; else nothing.
  if (!out.length && GOOD.includes(cls) && board?.user === mover && board.ideas?.played && !board.covered?.played && before) {
    const d = doesSentence(board.ideas.played, board, before, mover);
    if (d) {
      out.push({ ...own(d.text), ...(d.weak ? { weak: true } : {}) });
      tail = voice?.tail?.(cls === "good" ? "good" : "praise") ?? null;
    }
  }
  return { items: out, tail };
}

/** How many sentences a text has ("That pawn? Not worth it." has two). */
export function sentenceCount(text: string): number {
  return (text.match(/[.!?]+(?=\s|$)/g) ?? []).length || 1;
}

export const textOf = (s: Sentence) => s.segments.map((x) => x.text).join("");

/** At most `most` sentences in all, counted as a reader counts them: the
 *  explanations first, in order; where a coach's longer wording leaves no room for another
 *  explanation, the plain wording of the same fact; then Mila's hint, then a less certain remark,
 *  then the quip at the end, each only where there is room. */
export function fitTwo(composed: Composed, most = 2, tone = false): Sentence[] {
  const out = fitWithin(composed, most);
  // A coach who never sounds neutral (Burl): where neither his own words nor
  // his quip fit, one explanation in his words, or one with his quip, rather than two plain.
  if (!tone || out.some((s) => s.voiced) || !composed.items.length) return out;
  const first = composed.items.find((s) => !s.unsure && !s.hint);
  if (!first) return out;
  return fitWithin({ items: [first], tail: composed.tail }, most);
}

function fitWithin({ items, tail }: Composed, most: number): Sentence[] {
  const rank = (s: Sentence) => (s.unsure ? 2 : s.hint ? 1 : 0);
  const plainOf = (s: Sentence): Sentence | null => (s.plain ? { ...s, segments: [{ text: s.plain }], plain: undefined, voiced: undefined, ...(s.id ? { id: `${s.id}~` } : {}) } : null);
  const order = items.map((s, i) => ({ s, i })).sort((a, b) => rank(a.s) - rank(b.s) || a.i - b.i);
  const kept = new Map<number, Sentence>();
  let used = 0;
  for (const { s, i } of order) {
    const n = sentenceCount(textOf(s));
    if (used + n <= most) {
      kept.set(i, s);
      used += n;
      continue;
    }
    if (rank(s) > 0) continue;
    const p = plainOf(s);
    if (p && used + sentenceCount(textOf(p)) <= most) {
      kept.set(i, p);
      used += sentenceCount(textOf(p));
      continue;
    }
    for (const [j, k] of kept) {
      const q = rank(k) === 0 ? plainOf(k) : null;
      const saved = q ? sentenceCount(textOf(k)) - sentenceCount(textOf(q)) : 0;
      if (q && saved > 0 && used - saved + n <= most) {
        kept.set(j, q);
        kept.set(i, s);
        used += n - saved;
        break;
      }
    }
  }
  const out = [...kept.entries()].sort((a, b) => a[0] - b[0]).map(([, s]) => s);
  // The quip goes after the explanation, never alone.
  const last = out.map((s) => !s.unsure && !s.hint).lastIndexOf(true);
  if (tail && last >= 0 && used + sentenceCount(tail) <= most) {
    const s = out[last];
    out[last] = { ...s, segments: [...s.segments.slice(0, -1), { text: `${s.segments.at(-1)!.text} ${tail}` }], coach: true, voiced: true };
  }
  return out;
}

const GOOD = ["brilliant", "great", "best", "excellent", "good"];
const PROBLEMS = ["inaccuracy", "mistake", "miss", "blunder"];

// ---------- What a move does ----------

type Form = "does" | "can" | "instead" | "done";
type ActKey = keyof typeof m.explain.acts;
/** Whose view a sentence about a mistake takes: yours after your mistake, yours after theirs
 *  ("them"), or nobody's when your side is unknown. */
type Perspective = "you" | "them" | "either";
type Vary = (keys: readonly string[], lines: readonly string[]) => Picked;
/** A sentence and whether it is in the coach's own words. */
type Said = { text: string; coach: boolean; id?: string };

/** The acts each kind of sentence may say, the most pressing first. */
const ACTS = {
  does: ["threatensMate", "takes", "takesBack", "pins", "attacksDefender", "attacksPiece", "defends", "attacksPawn"],
  can: ["threatensMate", "takes", "pins", "attacksDefender", "attacksPiece", "givesCheck"],
  instead: ["threatensMate", "takes", "takesBack", "pins", "attacksDefender", "attacksPiece", "defends"],
} as const satisfies Record<string, readonly ActKey[]>;

/** Acts a developing move may add ("You bring your knight out, and it attacks …"). */
const WITH_DEVELOPS: readonly ActKey[] = ["pins", "attacksDefender", "attacksPiece", "defends", "attacksPawn", "threatensMate"];

/** What pieces are worth, to tell a greedy capture from a fair trade. */
const WORTH: Record<string, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 100 };

function idea<K extends Idea["kind"]>(d: Does, kind: K): Extract<Idea, { kind: K }> | undefined {
  return d.ideas.find((x): x is Extract<Idea, { kind: K }> => x.kind === kind);
}

interface Act {
  key: ActKey;
  values: Record<string, string>;
}

const actText = (a: Act, form: Form) => fmt(m.explain.acts[a.key][form], a.values);

/** Which act a sentence about a move is about: the first its facts allow. */
export function actKey(d: Does, form: keyof typeof ACTS): ActKey | null {
  return ACTS[form].find((key) => (key === "threatensMate" ? d.threatensMate : d.ideas.some((x) => x.kind === key))) ?? null;
}

/** The first act of a list the move's facts allow, with the pieces it names. */
function actOf(d: Does, n: Namer, mover: Side, list: readonly ActKey[]): Act | null {
  const other: Side = mover === "white" ? "black" : "white";
  for (const key of list) {
    let values: Record<string, string> | null = null;
    switch (key) {
      case "threatensMate":
        values = d.threatensMate ? {} : null;
        break;
      case "takes": {
        const i = idea(d, "takes");
        values = i ? { target: n.piece(i.piece) } : null;
        break;
      }
      case "takesBack":
        values = idea(d, "takesBack") ? {} : null;
        break;
      case "pins": {
        const i = idea(d, "pins");
        const to = i ? m.explain.pieces[i.to as PieceAt["piece"]] : undefined;
        values = i && to ? { target: n.piece(i.piece), to: fmt(m.explain.name.plain, { owner: n.owner(i.piece.color), piece: to }) } : null;
        break;
      }
      case "attacksDefender": {
        const i = idea(d, "attacksDefender");
        values = i ? { target: n.piece(i.target), defended: n.piece(i.defended) } : null;
        break;
      }
      case "attacksPiece":
      case "defends":
      case "attacksPawn": {
        const i = idea(d, key);
        values = i ? { target: n.piece(i.target) } : null;
        break;
      }
      case "givesCheck":
      case "checks":
        values = idea(d, "givesCheck") ? { owner: n.owner(other) } : null;
        break;
    }
    if (values) return { key, values };
  }
  return null;
}

/** The piece a move moves, and a namer for the pieces it acts on. `where`: "to" for your move
 *  (the board shows it where it landed), "from" for a move not played (the board shows its arrow
 *  from there). `kind`: the piece by its kind alone ("your knight"), as the board shows which. */
function moving(d: Does, board: Board | null, before: Chess, where: "to" | "from", kind: boolean): { n: Namer; name: string } | null {
  const after = played(before, d.uci);
  const from = parseSquare(d.uci.slice(0, 2));
  const piece = from === undefined ? undefined : before.board.get(from);
  if (!after || !piece) return null;
  const n = new Namer(board, where === "to" ? [after, before] : [before, after]);
  const at: PieceAt = { piece: piece.role, square: d.uci.slice(where === "to" ? 2 : 0, where === "to" ? 4 : 2), color: piece.color };
  return { n, name: kind ? fmt(m.explain.name.plain, { owner: n.owner(piece.color), piece: kindOf(at) }) : n.piece(at) };
}

/** Your good move: what it does ("Your knight attacks their queen."), or null. */
function doesSentence(d: Does, board: Board | null, before: Chess, mover: Side): { text: string; weak: boolean } | null {
  const t = m.explain.does;
  const mv = moving(d, board, before, "to", true);
  if (!mv) return null;
  const { n, name } = mv;
  const say = (template: string, values: Record<string, string> = {}, weak = false) => ({ text: sentenceCase(fmt(template, { piece: name, ...values })), weak });
  if (d.threatensMate) return say(t.act, { act: m.explain.acts.threatensMate.does });
  const castles = idea(d, "castles");
  if (castles) return say(castles.again ? t.castlesAgain : t.castles);
  const a = actOf(d, n, mover, ACTS.does);
  if (a?.key === "takesBack") return say(t.takesBack);
  if (a && d.develops && WITH_DEVELOPS.includes(a.key)) return say(t.developsAnd, { act: actText(a, "does") });
  if (a) return say(t.act, { act: actText(a, "does") }, a.key === "attacksPawn");
  if (idea(d, "blocksCheck")) return say(t.blocksCheck);
  if (idea(d, "retreats")) return say(t.retreats);
  if (d.develops) return say(t.develops, {}, true);
  const trade = idea(d, "offersTrade");
  if (trade) return say(t.offersTrade, { pieces: m.explain.piecesPlural[trade.piece as PieceAt["piece"]] ?? trade.piece }, true);
  const challenges = idea(d, "challenges");
  if (challenges) return say(t.challenges, { target: n.piece(challenges.target) }, true);
  if (idea(d, "takesCentre") || idea(d, "broadCentre")) return say(t.centre, {}, true);
  if (idea(d, "fianchetto")) return say(t.fianchetto, {}, true);
  const opens = idea(d, "opensLine");
  if (opens) return say(t.opensLine, { bishop: n.piece(opens.bishop) }, true);
  if (idea(d, "clearsCastling")) return say(t.clearsCastling, {}, true);
  return null;
}

/** The other side's best reply after a mistake, from your side: "Now their queen can attack your
 *  king." after yours, "Your knight can take their pawn on d4 now." after theirs. */
function nowSentence(d: Does, board: Board | null, before: Chess, side: Perspective, vary: Vary): Said | null {
  const mv = moving(d, board, before, "from", true);
  if (!mv) return null;
  const a = actOf(d, mv.n, before.turn, ACTS.can);
  if (!a) return null;
  const key = `${side}${d.develops ? "ComesOut" : ""}` as keyof typeof m.explain.now;
  const keys = [...(a.key === "takes" && !d.develops ? [`now.${side}Takes`] : []), `now.${key}`];
  const picked = vary(keys, m.explain.now[key]);
  return { text: sentenceCase(fmt(picked.template, { piece: mv.name, ...a.values, act: actText(a, "can") })), coach: picked.coach, id: picked.id };
}

/** What the better move would have done, without naming it: "Your king needed to get safe
 *  first." after your mistake, "They could have attacked your knight." after theirs. */
function insteadSentence(d: Does, board: Board | null, before: Chess, mover: Side, side: Perspective, vary: Vary): Said | null {
  const t = m.explain.instead[side] as Record<string, readonly string[] | undefined>;
  const mv = moving(d, board, before, "from", false);
  if (!mv) return null;
  const say = (kind: string, values: Record<string, string> = {}): Said => {
    const key = t[kind] ? kind : "act";
    const picked = vary([`instead.${side}.${kind}`, `instead.${side}.act`], t[key]!);
    return { text: sentenceCase(fmt(picked.template, { piece: mv.name, owner: mv.n.owner(mover), ...values })), coach: picked.coach, id: picked.id };
  };
  if (idea(d, "castles")) return say("castles");
  const a = actOf(d, mv.n, mover, ACTS.instead);
  const forms = (x: Act) => ({ ...x.values, instead: actText(x, "instead"), can: actText(x, "can"), done: actText(x, "done") });
  if (a) return say(a.key, forms(a));
  if (idea(d, "retreats") && t.retreats) return say("retreats");
  // A piece still at home by its kind alone: its square would all but name the move.
  if (d.develops && t.develops) return say("develops", { piece: moving(d, board, before, "from", true)?.name ?? mv.name });
  if ((idea(d, "takesCentre") || idea(d, "broadCentre")) && t.centre) return say("centre");
  const check = actOf(d, mv.n, mover, ["checks"]);
  return check ? say("act", forms(check)) : null;
}

/** A capture that gives more than it takes: the other side's best reply wins a piece worth more
 *  than the one taken (a fair trade is no greed). "that pawn", or null. */
function greedy(board: Board | null, before: Chess | null, after: Chess | null): string | null {
  const taken = grabbed(board, before);
  const to = board?.uci ? parseSquare(board.uci.slice(2, 4)) : undefined;
  const won = to === undefined ? undefined : before?.board.get(to);
  const reply = board?.ideas?.reply;
  const at = reply ? parseSquare(reply.uci.slice(2, 4)) : undefined;
  const lost = at === undefined ? undefined : after?.board.get(at);
  if (!taken || !won || !after || !lost || lost.color === after.turn) return null;
  return WORTH[lost.role] > WORTH[won.role] ? taken : null;
}

type Say = (key: string, values: Record<string, string>, line: FactLine | null, unsure?: boolean) => Sentence | null;

function problemSentence(f: Fact, i: number, cls: string, namer: (line: FactLine | null) => Namer, say: Say, board: Board | null, before: Chess | null, after: Chess | null): Sentence | null {
  switch (f.kind) {
    case "allowsMate":
    case "missedMate": {
      const allows = f.kind === "allowsMate";
      const key = f.moves === 1 && f.line ? (allows ? "allowsMate1" : "missedMate1") : f.back_rank ? (allows ? "allowsBackRank" : "missedBackRank") : allows ? "allowsMate" : "missedMate";
      return say(key, { n: number(f.moves), moves: moves(f.moves) }, f.line);
    }
    case "allowsPromotion":
    case "missedPromotion":
      return say(f.kind, { pawn: namer(f.line).piece(f.pawn) }, f.line);
    case "losesMaterial": {
      const n = namer(f.line);
      const { piece, motif, already, line } = f;
      if (motif?.kind === "hanging") {
        if (cheaper(motif.by, piece)) return say(already ? "stillTakenByCheaper" : "takenByCheaper", { piece: n.piece(piece), by: n.piece(motif.by) }, line);
        return say(already ? "stillHanging" : "hanging", { piece: n.piece(piece) }, line);
      }
      if (motif) return say("lossMotif", { motif: motifWords(motif, n, "can"), what: material(f, (p) => n.piece(p)) }, line);
      return say(already ? "stillLoses" : line.key > 1 ? "losesLater" : "loses", { what: material(f, (p) => n.piece(p)) }, line);
    }
    case "missedMaterial": {
      const n = namer(f.line);
      const { piece, motif, line } = f;
      if (motif?.kind === "hanging") {
        return say(cheaper(motif.by, piece) ? "missedByCheaper" : "missedFree", { piece: n.piece(piece), by: n.piece(motif.by) }, line);
      }
      if (motif) return say("missedMotif", { motif: motifWords(motif, n, "can"), what: material(f, (p) => n.piece(p)) }, line);
      return say("missedWins", { what: material(f, (p) => n.piece(p)) }, line);
    }
    case "positional": {
      const hint = f.hints[0];
      if (!hint) return null;
      const n = namer(null);
      const other: Side = f.side === "white" ? "black" : "white";
      return say(`hedge.${hint.kind}`, { own: n.owner(f.side), other: n.owner(other) }, null, true);
    }
    case "evalSwing": {
      // After a tactic the tactic says enough; else only a greedy capture is a fact of its own
      // (what is different now follows from the move's ideas).
      if (i > 0) return null;
      const taken = cls === "miss" || board?.covered?.grab ? null : greedy(board, before, after);
      return taken ? say("grab", { taken }, null) : null;
    }
    default:
      return null;
  }
}

/** Why a good move works. */
function goodSentence(f: Fact, namer: (line: FactLine | null) => Namer, say: Say): Sentence | null {
  switch (f.kind) {
    case "mates":
      if (f.moves === 1) return say("checkmate", {}, null);
      return say("mates", { n: number(f.moves), moves: moves(f.moves) }, f.line);
    case "takesBack":
      return say("takesBack", { piece: namer(f.line).piece(f.piece) }, null);
    case "winsMaterial": {
      const n = namer(f.line);
      if (f.back) return say("winsBack", {}, f.line);
      if (f.motif?.kind === "hanging" && f.trade?.won.length === 1 && same(f.trade.won[0], f.piece) && !f.trade.gave.length) return say("winsHanging", { piece: n.piece(f.piece) }, f.line);
      const what = material(f, (p) => n.piece(p));
      if (f.motif && f.motif.kind !== "hanging") return say("winsMotif", { what, motif: motifWords(f.motif, n, "does") }, f.line);
      return say("wins", { what }, f.line);
    }
    case "draws":
      return say("draws", {}, f.line);
    case "promotes":
      return say("promotes", { pawn: namer(f.line).piece(f.pawn) }, f.line);
    // "The only move", "a strong move": the badge says that already.
    default:
      return null;
  }
}

// ---------- Mila's hint ----------

/** The idea of the better move after a mistake, never the move itself: which of Mila's hints
 *  fits (`m.coaches.mila.hints`), or null. Only for a lost piece, an allowed mate and a
 *  recapture with the wrong piece. */
/** Mila's hint in words, the piece at stake named ("Protecting your knight on c6 was the safer
 *  choice."), or null. */
export function hintText(facts: Fact[], board: Board | null): string | null {
  const key = hintFor(facts, board);
  if (!key) return null;
  const f = facts[0];
  const before = setup(board?.fen);
  const piece = f?.kind === "losesMaterial" ? Namer.forLine(board, before, played(before, board?.uci), f.line).piece(f.piece) : "";
  return sentenceCase(fmt(m.coaches.mila.hints[key], { piece }));
}

export function hintFor(facts: Fact[], board: Board | null): keyof typeof m.coaches.mila.hints | null {
  const before = setup(board?.fen);
  const uci = board?.uci;
  const best = board?.best;
  if (!before || !uci || !best || best === uci) return null;
  const from = best.slice(0, 2);
  const to = best.slice(2, 4);
  const mover = before.turn;
  const fromSq = parseSquare(from);
  const moving = fromSq === undefined ? undefined : before.board.get(fromSq);
  const castles = moving?.role === "king" && Math.abs((parseSquare(to) ?? 0) % 8 - (fromSq ?? 0) % 8) >= 2;
  const f = facts[0];
  if (!f) return null;
  if (f.kind === "allowsMate") return castles ? "castle" : "safer";
  if (f.kind === "losesMaterial") {
    const piece = f.piece;
    if (piece.square === uci.slice(2, 4) && from === uci.slice(0, 2)) return "otherSquare";
    if (from === piece.square) {
      const toSq = parseSquare(to);
      const ahead = (s: number) => (mover === "white" ? s >> 3 : 7 - (s >> 3));
      return toSq !== undefined && fromSq !== undefined && ahead(toSq) < ahead(fromSq) ? "moveBack" : "moveAway";
    }
    if (castles) return "castle";
    // The piece is protected after the better move.
    const afterBest = played(before, best);
    const sq = parseSquare(piece.square);
    if (afterBest && sq !== undefined && afterBest.board.get(sq)?.color === mover && afterBest.kingAttackers(sq, mover, afterBest.board.occupied).nonEmpty()) return "protect";
    return "safer";
  }
  // Took back with the wrong piece.
  if (board.prev && uci.slice(2, 4) === board.prev.slice(2, 4) && to === uci.slice(2, 4) && from !== uci.slice(0, 2)) return "takeBack";
  return null;
}

// ---------- Board marks, key moments, summaries ----------

/** Squares to mark on the board for one fact. */
export function factSquares(fact: Fact | undefined): FactSquares {
  if (!fact) return { target: null, by: null };
  switch (fact.kind) {
    case "losesMaterial":
    case "missedMaterial":
    case "winsMaterial":
      // A pin that breaks: the piece that takes is the one that was pinned.
      return { target: fact.piece.square, by: (fact.motif?.kind === "pinBreaks" ? fact.motif.pinned : fact.motif?.by)?.square ?? null };
    case "allowsPromotion":
    case "missedPromotion":
    case "promotes":
      return { target: fact.square, by: fact.pawn.square };
    case "takesBack":
      return { target: fact.piece.square, by: null };
    default:
      return { target: null, by: null };
  }
}

/** The squares the board marks for a move: those of the first fact that names any. `won`
 *  when the piece is (or could have been) won by the mover, `lost` when the move loses it. */
export function moveMarks(facts: Fact[]): (FactSquares & { tone: "won" | "lost" }) | null {
  for (const f of facts) {
    const sq = factSquares(f);
    if (sq.target || sq.by) return { ...sq, tone: f.kind === "losesMaterial" || f.kind === "allowsPromotion" ? "lost" : "won" };
  }
  return null;
}

/** Whether a move takes back on the square the opponent's move before it just captured on. */
export function recaptures(node: { uci?: string; san?: string; parent?: { uci?: string; san?: string } } | undefined): boolean {
  const prev = node?.parent;
  if (!node?.uci || !node.san?.includes("x") || !prev?.uci || !prev.san?.includes("x")) return false;
  return node.uci.slice(2, 4) === prev.uci.slice(2, 4);
}

type MoveNode = Parameters<typeof recaptures>[0];

/** The key moments the review shows, in the overview and while stepping through: a Great move
 *  that only takes back what was just captured is not one. `main[i]` is the node of ply i + 1. */
export function keyMoments<T extends { ply: number; is_key_moment: boolean; class: string }>(moves: T[], main: MoveNode[]): T[] {
  return moves.filter((x) => x.is_key_moment && !(x.class === "great" && recaptures(main[x.ply - 1])));
}

/** A short summary of a move's main fact, for the key moments list (null if none). */
export function summary(facts: Fact[], mover: Side, cls: string): string | null {
  const t = m.explain.short;
  const motifName = (mo: Motif | null) => (mo && mo.kind !== "hanging" ? m.explain.motifNames[mo.kind] : "");
  const f = facts[0];
  if (!f) return null;
  const sacrificed = f.kind === "sacrifice" ? f : null;
  const g = sacrificed ? facts[1] : f;
  const sac = sacrificed ? fmt(t.sacrifice, { piece: kindOf(sacrificed.piece) }) : null;
  switch (g?.kind) {
    case "allowsMate":
      return g.moves === 1 ? t.allowsMate1 : fmt(t.allowsMate, { n: g.moves });
    case "missedMate":
      return g.moves === 1 ? t.missedMate1 : fmt(t.missedMate, { n: g.moves });
    case "allowsPromotion":
      return t.allowsPromotion;
    case "missedPromotion":
      return t.missedPromotion;
    case "losesMaterial": {
      const what = g.motif?.kind === "hanging" ? fmt(m.explain.the, { piece: kindOf(g.piece) }) : material(g);
      const mo = motifName(g.motif);
      return mo ? fmt(t.losesTo, { what, motif: mo }) : fmt(t.loses, { what });
    }
    case "missedMaterial": {
      const what = g.motif?.kind === "hanging" ? fmt(m.explain.the, { piece: kindOf(g.piece) }) : material(g);
      const mo = motifName(g.motif);
      return mo ? fmt(t.missedWith, { what, motif: mo }) : fmt(t.missed, { what });
    }
    case "mates":
      if (g.moves === 1) return t.checkmate;
      return sacrificed ? fmt(t.sacrificeMate, { piece: kindOf(sacrificed.piece), n: g.moves }) : fmt(t.mates, { n: g.moves });
    case "draws":
      return sacrificed ? fmt(t.sacrificeDraw, { piece: kindOf(sacrificed.piece) }) : t.draws;
    case "winsMaterial": {
      if (sac) return sac;
      const what = material(g);
      const mo = motifName(g.motif);
      if (g.back) return t.winsBack;
      return mo ? fmt(t.winsWith, { what, motif: mo }) : fmt(t.wins, { what });
    }
    case "promotes":
      return sac ?? t.promotes;
    case "takesBack":
      return t.takesBack;
    case "onlyMove":
      return t.onlyMove;
    case "evalSwing": {
      if (sac) return sac;
      if (cls === "brilliant" || cls === "great") return null;
      const key = evalKey(g, mover, cls);
      return key === "stillWinning" || key === "worseBig" ? t.worse : t[key];
    }
    default:
      return sac;
  }
}

/** The hints a positional fact can carry (for the tests). */
export const HINT_KINDS: readonly Hint["kind"][] = ["doubledPawns", "isolatedPawn", "badBishop", "kingCover", "passedPawn", "bishopPair", "openFile"];
