// Coaches as the voice of the review's explanations: Burl and Mila. The facts stay those of the
// move explanations (`explain.ts`); a coach only says them in its own words, all written
// beforehand. For the situations that come up most it has whole lines of its own
// (`i18n/coach-lines.ts`), each said only where it is true (`coach-truth.ts`); for the rest its
// wording of the plain sentences (`m.coaches.<id>`).
//
// Rules for every voice: every sentence says what happened or what the move does, a judgement or a
// quip is at most added to it (`tails`); at most two sentences a move, no move in the text. No line
// comes twice in a game, and a new game takes the lines that were not said for longest; what was
// said where is kept with the game, so it reads the same when opened again. Where no line is true,
// or all have been said, the coach keeps quiet. After a good move of yours it says the
// one reason that matters most (`reasonFor`), something minor not right after a move it spoke about,
// of the moves that only develop the two that matter most, and praises only a move rated Excellent or
// better; your opponent's quiet moves stay silent. Once a game at most it remembers something over
// the whole game (`memories`). Mila adds: after an allowed mate the idea of the better move as her
// second sentence, never the move; one exclamation mark a move at most; and the chess terms in her
// sentences explained once a game in a box below them (at most two boxes a move).

import { DEVELOPMENT, happenings, honest, isProblem, memories, plainGood, reasonFor, sentenceCovered, weighed, type Course, type GameMove, type Happening, type MemoryEvent, type Reason } from "./coach-truth";
import { compose, fitTwo, hintText, played, sentenceCount, setup, textOf, type Board, type Composed, type Picked, type Segment, type Sentence, type Voicing } from "./explain";
import type { Fact, MoveClassId, Side, Voice } from "./ipc";
import { fmt, m } from "./i18n";
import { COACH_LINES, MEMORY_LINES, type CoachLine, type LineSet } from "./i18n/coach-lines";

/** The coaches; the plain voice is no coach ("No coach" in Settings). */
export type CoachId = "burl" | "mila";

/** The choices in their order: Burl, Mila, no coach (Settings → Review, the setup). */
export const VOICES: readonly Voice[] = ["burl", "mila", "standard"];

/** Whose move the coach talks about: yours, or your opponent's. */
export type Who = "you" | "them";

/** Sentences a move gets at most, in every voice. */
export const MOST = 2;

/** What sets a coach apart beyond its words. */
interface Manner {
  /** "Less certain" remarks a game. */
  hunches: number;
  /** Says the idea of the better move after a mistake of yours. */
  hints: boolean;
  /** Explains the chess terms in boxes. */
  terms: boolean;
  /** Exclamation marks a move at most. */
  exclamations: number;
  /** Never sounds neutral: a move he talks about always has his own words or his quip. */
  tone: boolean;
}

const MANNER: Record<CoachId, Manner> = {
  burl: { hunches: 2, hints: false, terms: false, exclamations: Infinity, tone: true },
  mila: { hunches: 1, hints: true, terms: true, exclamations: 1, tone: false },
};

/** Burl's "Less certain" remarks a game (kept for the tests and the docs). */
export const HUNCHES = MANNER.burl.hunches;

/** The coach's portrait, served from `public/coaches/`. */
export const portrait = (coach: CoachId) => `coaches/${coach}.svg`;

/** A coach's lines by key; `hedge.<name>` and `after.<class>` keys sit in groups of their own. */
type Lines = { readonly [key: string]: readonly string[] | Lines | undefined };

/** The variants for a key such as `hanging` or `hedge.kingCover`. */
function linesFor(lines: Lines, key: string): readonly string[] | undefined {
  let at: Lines | readonly string[] | undefined = lines;
  for (const part of key.split(".")) at = at && !Array.isArray(at) ? (at as Lines)[part] : undefined;
  return Array.isArray(at) ? at : undefined;
}

/** FNV-1a, 32 bits: a stable number for a string. */
export function hash(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/** What a coach said before: in this game when it was opened before (line ids by ply), and when
 *  last in other games (higher is later). */
export interface Past {
  said: Record<number, readonly string[]>;
  last: Record<string, number>;
}

const NO_PAST: Past = { said: {}, last: {} };

/** A voice through one game, a coach's or the plain one (`coach` null). A coach takes, of the lines
 *  that fit, one not said in this game yet: the one kept for this move, else the one not said for
 *  longest, else by the game's own order. The plain voice goes through its wordings in that order. */
export class GameVoice implements Voicing {
  /** Whose move is being explained; `null` when your side is unknown: the plain voice. */
  who: Who | null = null;
  /** The lines said, by ply. */
  readonly said: Record<number, string[]> = {};
  private ply = 0;
  private uses = new Map<string, number>();
  private used = new Set<string>();
  private texts = new Set<string>();
  /** Picked for this move, and the quip picked last. */
  private picked = new Set<string>();
  private quip: string | null = null;
  private readonly kept: Set<string>;

  constructor(
    private readonly game: number,
    private readonly coach: CoachId | null = "burl",
    private readonly past: Past = NO_PAST,
  ) {
    this.kept = new Set(Object.values(past.said).flat());
  }

  /** The next move to speak about. */
  begin(ply: number, who: Who | null): void {
    this.ply = ply;
    this.who = who;
    this.picked.clear();
    this.quip = null;
  }

  /** Marks what was said about the move; the rest of what was picked stays free. */
  end(out: readonly Sentence[], tail: string | null): void {
    const ids = out.flatMap((s) => (s.id ? [s.id] : []));
    if (tail && this.quip && out.some((s) => textOf(s).endsWith(tail))) ids.push(this.quip);
    for (const id of ids) this.used.add(id);
    for (const s of out) this.texts.add(tail && textOf(s).endsWith(` ${tail}`) ? textOf(s).slice(0, -tail.length - 1) : textOf(s));
    if (ids.length) this.said[this.ply] = ids;
  }

  /** Whether the very same words were already said in this game. */
  repeats(s: Sentence): boolean {
    return this.texts.has(textOf(s));
  }

  /** A game opened again: only what was said at this move, also where another sentence was left out
   *  then. All of it when the move is told differently now (rated anew). */
  asBefore(c: Composed): Composed {
    const before = this.past.said[this.ply] ?? [];
    const said = (s: Sentence) => !!s.id && (before.includes(s.id) || before.includes(`${s.id}~`));
    if (!c.items.some(said)) return c;
    return { items: c.items.filter((s) => !s.id || said(s)), tail: this.quip && before.includes(this.quip) ? c.tail : null };
  }

  /** One of these lines, or null when all were said in this game (`again`: then one of them all
   *  the same, for the plain wordings a coach falls back on). */
  private choose(ids: readonly string[], again = false): string | null {
    const before = this.past.said[this.ply] ?? [];
    let free = ids.filter((id) => !this.used.has(id) && !this.picked.has(id));
    if (!free.length && again) free = ids.filter((id) => !this.picked.has(id));
    const here = free.find((id) => before.includes(id) || before.includes(`${id}~`));
    // A line kept for another move of this game waits for that one, as long as there are others.
    const open = free.filter((id) => !this.kept.has(id));
    const from = here ? [here] : open.length ? open : free;
    const age = (id: string) => this.past.last[id] ?? 0;
    const id = [...from].sort((a, b) => age(a) - age(b) || hash(`${this.game}:${a}`) - hash(`${this.game}:${b}`))[0] ?? null;
    if (id) this.picked.add(id);
    return id;
  }

  private from(lines: readonly string[], slot: string, again = false): { template: string; id: string } | null {
    const id = this.choose(lines.map((_, i) => `${slot}.${i + 1}`), again);
    return id ? { template: lines[Number(id.slice(slot.length + 1)) - 1], id } : null;
  }

  /** The next wording of the plain voice, by the game's order for `slot`. */
  private line(lines: readonly string[], slot: string): string {
    const n = this.uses.get(slot) ?? 0;
    this.uses.set(slot, n + 1);
    return lines[(hash(`${this.game}:${slot}`) + n) % lines.length];
  }

  /** A plain wording, in a coach's mouth too. */
  private plain(lines: readonly string[], slot: string): Picked {
    if (!this.speaking()) return { template: this.line(lines, slot), coach: false };
    return { ...this.from(lines, slot, true)!, coach: false };
  }

  pick(key: string, plain: readonly string[]): Picked | null {
    const lines = this.coach && this.who ? linesFor(m.coaches[this.coach][this.who] as unknown as Lines, key) : undefined;
    if (!lines?.length) return plain.length ? this.plain(plain, `plain.${key}`) : { template: key, coach: false };
    const found = this.from(lines, `${this.who}.${key}`);
    return found && { ...found, coach: true };
  }

  vary(keys: readonly string[], lines: readonly string[]): Picked {
    const own = this.coach && this.who ? (m.coaches[this.coach] as { explain?: Lines }).explain : undefined;
    for (const key of own ? keys : []) {
      const mine = linesFor(own!, key);
      const found = mine?.length ? this.from(mine, `explain.${key}`) : null;
      if (found) return { ...found, coach: true };
    }
    return this.plain(lines, `vary.${keys.at(-1)}`);
  }

  /** A quip for an explanation; after good moves Burl's every time (he never sounds neutral),
   *  Mila's every third. */
  tail(key: string): string | null {
    if (!this.coach || !this.who) return null;
    const own = m.coaches[this.coach][this.who] as unknown as Lines;
    // A strong move may get praise as well as the quips for any good one.
    const quips = (key === "praise" ? ["good", "praise"] : [key]).flatMap((k) => (linesFor(own, `tails.${k}`) ?? []).map((text, i) => ({ text, id: `${this.who}.tails.${k}.${i + 1}` })));
    if (!quips.length) return null;
    if (key === "good" || key === "praise") {
      const n = this.uses.get("tails.good.turn") ?? 0;
      this.uses.set("tails.good.turn", n + 1);
      if (this.coach === "mila" && n % 3 !== 0) return null;
    }
    this.quip = this.choose(quips.map((x) => x.id));
    return quips.find((x) => x.id === this.quip)?.text ?? null;
  }

  speaking(): boolean {
    return this.coach !== null && this.who !== null;
  }

  /** The coach's own line for the first situation that has a true one left. */
  own(list: readonly Happening[]): { sentence: Sentence; of: Happening } | null {
    if (!this.coach) return null;
    for (const h of list) {
      const fits = this.fitting(h);
      // "It costs you material" only where nothing more exact is left to say.
      const exact = fits.filter((l) => !l.when?.includes("general"));
      const id = this.choose(exact.map((l) => `${h.situation}.${l.id}`)) ?? this.choose(fits.map((l) => `${h.situation}.${l.id}`));
      const line = fits.find((l) => `${h.situation}.${l.id}` === id);
      if (id && line) return { sentence: { ...written(line.text, h.piece), line: h.line, id }, of: h };
    }
    return null;
  }

  /** The coach's lines that are true for a situation, said already or not. */
  fitting(h: Happening): readonly CoachLine[] {
    const set: LineSet = COACH_LINES[h.situation];
    if (!this.coach || set.when?.some((t) => !h.traits.has(t))) return [];
    return set[this.coach].filter((l) => (h.piece || !l.text.includes("{p}")) && (l.when ?? []).every((t) => h.traits.has(t)));
  }

  /** What the coach remembers at this move. */
  remember(e: MemoryEvent): Sentence | null {
    if (!this.coach) return null;
    const lines = MEMORY_LINES[e.kind][this.coach];
    const id = this.choose(lines.map((l) => `memory.${e.kind}.${l.id}`));
    const line = lines.find((l) => `memory.${e.kind}.${l.id}` === id);
    return id && line ? { ...written(line.text, e.piece), line: null, id } : null;
  }
}

/** A written line with the kind of its piece. */
function written(text: string, piece: keyof typeof m.explain.pieces | null): Pick<Sentence, "segments" | "coach" | "voiced"> {
  return { segments: [{ text: text.replaceAll("{p}", piece ? m.explain.pieces[piece] : "") }], coach: true, voiced: true };
}

/** "Three good moves" happens in many games: a coach remembers it in every third at most. */
const RUN_EVERY = 3;

/** What the coach remembers in this game, if anything: the most telling event; a good run only
 *  when there is no other. */
export function remembered(game: number, events: readonly MemoryEvent[]): MemoryEvent | null {
  return events.find((e) => e.kind !== "goodRun" || hash(`${game}:run`) % RUN_EVERY === 0) ?? null;
}

/** How far the expected points are from even when a game counts as won or lost. */
const DECIDED = 0.47;

/** True and worth a word, but not right after a move the coach spoke about. */
const minor = (h: Happening) => h.situation === "centre" || h.situation === "trade" || (h.situation === "attacks" && h.piece === "pawn");

/** At most this many sentences a game about bringing pieces out. */
const DEVELOPMENTS = 2;
/** The moves whose developing is told: the ones that matter most, the earlier of two alike. What was
 *  told when the game was read before stays told. */
function developments(reasons: ReadonlyMap<number, Reason>, past: Past | null): Set<number> {
  const rank = (ply: number) => DEVELOPMENT.indexOf(reasons.get(ply)!.situation!);
  const told = (ply: number) => (past?.said[ply] ?? []).some((id) => id.startsWith(`${reasons.get(ply)!.situation}.`));
  const all = [...reasons.keys()].filter((ply) => rank(ply) >= 0);
  return new Set(all.sort((a, b) => Number(told(b)) - Number(told(a)) || rank(a) - rank(b) || a - b).slice(0, DEVELOPMENTS));
}
/** The opening's length in plies, where the review names no phase. */
const OPENING = 24;

const reasonOf = (b: Board, earlier: Board | null, course: Course) => {
  const before = setup(b.fen);
  const after = played(before, b.uci);
  return before && after && b.ideas?.played ? reasonFor(before, after, b.ideas.played, earlier, b, course) : null;
};

/** A move of the game as the review rates it. */
export type RatedMove = GameMove;

/** A chess term explained below a move's sentences. */
export interface TermNote {
  term: TermId;
  name: string;
  note: string;
}

/** What is said in a game, in a coach's voice or the plain one (`coach` null): the sentences of
 *  each move, and (Mila) the terms explained at each move. */
export interface Voiced {
  coach: CoachId | null;
  said: Map<number, Sentence[]>;
  notes: Map<number, TermNote[]>;
  /** The piece a coach's line names, where the board shows two of its kind and marks neither. */
  marks: Map<number, { square: string; yours: boolean }>;
  /** The written lines said, by ply: to be kept with the game. */
  lines: Record<number, string[]>;
}

export interface VoiceOptions {
  /** The coach; null for the plain voice ("No coach"). Burl when left out. */
  coach?: CoachId | null;
  /** Where each move was played, so that pieces are named in words. */
  board?: (ply: number) => Board | null;
  /** What the coach said before. */
  past?: Past | null;
  /** False: no quip at the end of an explanation. */
  quips?: boolean;
}

/** A game's explanations, move by move in order (the order fixes the variants). `user`: your
 *  side, `null` when unknown (then a coach keeps quiet and the plain voice is used). */
export function voiceGame(game: number, user: Side | null, moves: readonly RatedMove[], found: (ply: number) => Fact[], options: VoiceOptions = {}): Voiced {
  const coach = options.coach === undefined ? "burl" : options.coach;
  const facts = (ply: number) => (coach && user ? honest(user, found(ply), options.board?.(ply) ?? null) : found(ply));
  const manner: Manner = coach ? MANNER[coach] : { hunches: Infinity, hints: false, terms: false, exclamations: Infinity, tone: false };
  const voice = new GameVoice(game, coach, options.past ?? undefined);
  const said = new Map<number, Sentence[]>();
  const marks: Voiced["marks"] = new Map();
  const board = (ply: number): Board | null => options.board?.(ply) ?? (user ? { user } : null);
  // Only after an allowed mate or a trade that loses: a coach's own line says enough.
  const hint = (mv: RatedMove) => {
    const f = facts(mv.ply);
    if (!manner.hints || !user || mv.color !== user || !isProblem(mv.class) || !f.length || f[0].kind === "evalSwing") return null;
    return hintText(f, board(mv.ply));
  };
  // Room for the facts' sentences (a hint is said only where room is left).
  const room = () => MOST;
  const hunches = user && manner.hunches < Infinity ? fewHunches(game, user, moves, facts, manner.hunches, room) : null;
  const sorted = [...moves].sort((a, b) => a.ply - b.ply);
  const event = coach && user && options.board ? remembered(game, memories(user, sorted, facts, options.board)) : null;
  // Whether your last move was spoken about: then something minor is left out.
  let spoke = false;
  // Why each good move of yours was good, and which of them get a sentence about developing.
  const reasons = new Map<number, Reason>();
  const touched = new Set<string>();
  for (const mv of coach && user ? sorted : []) {
    const b = board(mv.ply);
    const reason = b && mv.color === user && mv.ply !== event?.ply && plainGood(mv.class, facts(mv.ply))
      ? reasonOf(weighed(b), options.board?.(mv.ply - 1) ?? null, { touched, opening: mv.phase ? mv.phase === "opening" : mv.ply <= OPENING, endgame: mv.phase === "endgame", decided: Math.abs((mv.ep_after ?? 0.5) - 0.5) >= DECIDED }) : null;
    if (reason) reasons.set(mv.ply, reason);
    for (const s of [b?.uci?.slice(0, 2), b?.uci?.slice(2, 4)]) if (s) touched.add(s);
  }
  const developing = developments(reasons, options.past ?? null);
  for (const mv of sorted) {
    const all = facts(mv.ply);
    const f = hunches && !hunches.has(mv.ply) ? all.filter((x) => x.kind !== "positional") : all;
    const who: Who | null = user ? (mv.color === user ? "you" : "them") : null;
    voice.begin(mv.ply, who);
    const whole = board(mv.ply);
    const b = coach && whole ? weighed(whole) : whole;
    const memory = event?.ply === mv.ply ? voice.remember(event) : null;
    let composed: Composed;
    // A coach's own line is said as it was written, however it is cut into sentences.
    let only: Sentence | null = memory;
    let mark: { square: string; yours: boolean } | null = null;
    if (memory) composed = { items: [memory], tail: null };
    else if (coach && user && b) {
      const earlier = options.board?.(mv.ply - 1) ?? null;
      const reason = reasons.get(mv.ply) ?? null;
      const found = happenings(user, mv.color, mv.class, f, b, options.board?.(mv.ply + 2) ?? null, earlier, reason, !options.board || !!options.board(mv.ply + 1)?.uci);
      // Enough said about bringing the pieces out: such a move stays without a sentence.
      const enough = !!reason?.situation && DEVELOPMENT.includes(reason.situation) && !developing.has(mv.ply);
      const own = enough ? null : voice.own(found);
      // The plain words stand in only where the coach has no line that fits, not where all were said.
      const told = enough || !reason?.plain || found.some((x) => voice.fitting(x).length > 0);
      const rest = sentenceCovered(who === "you", found, own?.of ?? null, f, reason?.plain ? { ...b, ideas: { ...b.ideas!, played: reason.plain } } : b, told);
      composed = compose(rest.facts, mv.color, mv.class, voice, rest.board);
      const h = who === "you" && rest.facts[0] === f[0] ? hint(mv) : null;
      if (h) composed.items.push({ segments: [{ text: h }], line: null, coach: true, hint: true });
      if (own) composed = { items: [own.sentence, ...composed.items], tail: null };
      if (own && sentenceCount(textOf(own.sentence)) >= MOST) only = own.sentence;
      if (own && minor(own.of)) own.sentence.weak = true;
      if (own?.of.square) mark = { square: own.of.square, yours: own.of.situation !== "attacks" && own.of.situation !== "pins" };
      composed.items = composed.items.filter((s) => !voice.repeats(s));
      composed = voice.asBefore(composed);
    } else composed = compose(f, mv.color, mv.class, voice, b);
    if (who === "you" && spoke && composed.items.length && composed.items.every((s) => s.weak)) {
      composed.items = [];
      only = null;
    }
    if (options.quips === false) composed.tail = null;
    let out = only ? [only] : fitTwo(composed, MOST, manner.tone);
    // Burl never sounds neutral: where he has no word of his own left, he says nothing.
    if (manner.tone && who && !out.some((s) => s.voiced)) out = [];
    voice.end(out, composed.tail);
    if (manner.exclamations < Infinity) out = fewExclamations(out, manner.exclamations);
    if (who === "you") spoke = out.length > 0;
    if (out.length) said.set(mv.ply, out);
    if (out.length && mark) marks.set(mv.ply, mark);
  }
  const notes = manner.terms && user ? explainTerms(sorted, said) : new Map<number, TermNote[]>();
  return { coach, said, notes, marks, lines: voice.said };
}

/** Why a move is taken back while playing on from a mistake: the review's words for the facts about
 *  that move, without quips (`last`: when each line was said before in this exercise). Null where
 *  nothing sure is known, or the coach has no words of its own. */
export function whyTakenBack(game: number, user: Side, move: RatedMove, facts: Fact[], board: Board, coach: CoachId | null, last: Record<string, number> = {}): { coach: CoachId | null; sentences: Sentence[]; notes: TermNote[]; lines: string[] } | null {
  const v = voiceGame(game, user, [move], () => facts, { coach, board: (ply) => (ply === move.ply ? board : null), past: { said: {}, last }, quips: false });
  const sentences = (v.said.get(move.ply) ?? []).filter((s) => !s.unsure);
  return sentences.length ? { coach, sentences, notes: v.notes.get(move.ply) ?? [], lines: v.lines[move.ply] ?? [] } : null;
}

/** Keeps the first `n` exclamation marks of a move's sentences; later ones become full stops. */
function fewExclamations(out: Sentence[], n: number): Sentence[] {
  let left = n;
  return out.map((s) => ({
    ...s,
    segments: s.segments.map((seg) => ({ ...seg, text: seg.text.replace(/!/g, () => (left-- > 0 ? "!" : ".")) })),
  }));
}

/** The positional remarks ("Less certain") a coach keeps in a game: at most `n`, of your moves
 *  first, then of your opponent's; which ones is fixed by the game. The others are left out in
 *  its voice (it never leaves a move without a sentence: a positional remark always follows
 *  another fact). Only where the remark fits into the move's sentences (`room`). */
function fewHunches(game: number, user: Side, moves: readonly RatedMove[], facts: (ply: number) => Fact[], n: number, room: (mv: RatedMove) => number): Set<number> {
  const fits = (mv: RatedMove) => {
    const i = facts(mv.ply).findIndex((f) => f.kind === "positional");
    return i >= 0 && i < room(mv);
  };
  const order = (side: (c: Side) => boolean) =>
    moves
      .filter((x) => side(x.color) && fits(x))
      .map((x) => x.ply)
      .sort((a, b) => hash(`${game}:hunch:${a}`) - hash(`${game}:hunch:${b}`) || a - b);
  return new Set([...order((c) => c === user), ...order((c) => c !== user)].slice(0, n));
}

// ---------- Terms (Mila) ----------

/** How each term is found in a sentence, in the plain words of the catalog (`m.explain`,
 *  `m.coaches.mila`). Checked in this order; a later term never overlaps an earlier one. */
const TERMS = {
  backRank: /\b(?:shut in (?:by|behind) (?:its|their) own pawns|own pawns keep your king from getting away)\b/i,
  mateIn: /\b(?:forced checkmate|force checkmate|checkmate in (?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|\d+) moves?)\b/i,
  discovered: /\b(?:uncovers?|discovered attack)\b/i,
  removesDefender: /\b(?:only guard|pulled away|also wins|removed? the defender)\b/i,
  sacrifice: /\b(?:on purpose|sacrifice|giv(?:e|ing) up (?:your|the))\b/i,
  fork: /\bforks?\b|\battacks?\b(?=[^.!?]*\bat once\b)/i,
  skewer: /\bskewer\b|\bhits?\b(?=[^.!?]*\bbehind it\b)/i,
  pin: /\b(?:stuck|pin|pins|pinned)\b/i,
  trapped: /\b(?:no way out|no safe square left)\b/i,
  hanging: /\b(?:unprotected|hanging)\b/i,
  promotion: /\b(?:bec(?:omes?|ame) a queen|new queen|into a queen|is a queen now|now it's a queen)\b/i,
  advantage: /\badvantage\b/i,
  isolated: /\b(?:all alone|ends? up alone|on its own|end up alone)\b/i,
  doubled: /\bon (?:the same|one) line\b/i,
  passed: /\bfree path\b/i,
  bishopPair: /\bboth of \S+ bishops\b/i,
  badBishop: /\bblocked by\b/i,
  openFile: /\bopen line\b/i,
  kingCover: /\bfewer pawns\b/i,
} as const;

export type TermId = keyof typeof TERMS;

/** Every term Mila explains (for the tests: each has a box in the catalog). */
export const TERM_IDS = Object.keys(TERMS) as TermId[];

/** At most this many boxes under one move. */
export const NOTES_PER_MOVE = 2;

/** Marks the terms in each move's sentences (the first time a term comes up in a move) and says
 *  each one's note once a game, at the first move where there is room for it. */
function explainTerms(moves: readonly RatedMove[], said: Map<number, Sentence[]>): Map<number, TermNote[]> {
  const notes = new Map<number, TermNote[]>();
  const explained = new Set<TermId>();
  const glossary: Record<TermId, { name: string; note: string }> = m.coaches.mila.terms;
  for (const mv of moves) {
    const out = said.get(mv.ply);
    if (!out) continue;
    const seen = new Set<TermId>();
    const here: TermNote[] = [];
    said.set(
      mv.ply,
      out.map((s) => ({
        ...s,
        segments: s.segments.flatMap((seg) => {
          if (seg.term) return [seg];
          return mark(seg.text, (term) => {
            if (seen.has(term)) return false;
            seen.add(term);
            if (!explained.has(term) && here.length < NOTES_PER_MOVE) {
              explained.add(term);
              here.push({ term, ...glossary[term] });
            }
            return true;
          });
        }),
      })),
    );
    if (here.length) notes.set(mv.ply, here);
  }
  return notes;
}

/** Splits a text into plain text and terms; `take` says whether a term found is marked. */
function mark(text: string, take: (term: TermId) => boolean): Segment[] {
  type Hit = { term: TermId; at: number; end: number };
  const hits: Hit[] = [];
  for (const [term, re] of Object.entries(TERMS) as [TermId, RegExp][]) {
    const found = new RegExp(re.source, re.flags.includes("g") ? re.flags : re.flags + "g");
    for (const h of text.matchAll(found)) {
      const at = h.index ?? 0;
      const end = at + h[0].length;
      if (!hits.some((x) => at < x.end && end > x.at)) hits.push({ term, at, end });
    }
  }
  hits.sort((a, b) => a.at - b.at);
  const out: Segment[] = [];
  let last = 0;
  for (const h of hits) {
    if (!take(h.term)) continue;
    if (h.at > last) out.push({ text: text.slice(last, h.at) });
    out.push({ text: text.slice(h.at, h.end), term: h.term });
    last = h.end;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out.length ? out : [{ text }];
}

/** A term's note, for the underline's tooltip (Mila's terms). */
export function termNote(term: string): string | undefined {
  return (m.coaches.mila.terms as Record<string, { note: string } | undefined>)[term]?.note;
}

// ---------- The closing line ----------

/** Your numbers in a game, for the closing line. */
export interface GameNumbers {
  blunders: number;
  mistakes: number;
  misses: number;
  /** Your opponent's blunders. */
  theirBlunders: number;
  accuracy: number | null;
  /** From your side. */
  result: "win" | "loss" | "draw";
}

/** A coach's one closing line for the overview, from your numbers (null when your side is
 *  unknown). The first that fits: two or more blunders of yours; a game without blunders,
 *  mistakes and misses (a high accuracy said as such); a win against more blunders than yours;
 *  else the result. */
export function closingLine(game: number, n: GameNumbers | null, coach: CoachId = "burl"): string | null {
  if (!n) return null;
  const c = m.coaches[coach].closing;
  const one = (key: keyof typeof c, values: Record<string, string | number> = {}) => {
    const lines = c[key];
    return fmt(lines[hash(`${game}:closing:${key}`) % lines.length], values);
  };
  if (n.blunders >= 2) return one("blunders", { n: n.blunders });
  if (n.blunders + n.mistakes + n.misses === 0) return n.accuracy != null && n.accuracy >= 90 ? one("accuracy", { accuracy: n.accuracy.toFixed(1) }) : one("clean");
  if (n.result === "win" && n.theirBlunders >= 2 && n.theirBlunders > n.blunders) return one("theirBlunders", { n: n.theirBlunders });
  return one(n.result);
}

/** Your numbers from the review's moves and the result ("1-0" …). */
export function gameNumbers(user: Side | null, moves: readonly RatedMove[], accuracy: number | null, result: string): GameNumbers | null {
  if (!user) return null;
  const count = (side: Side, cls: MoveClassId) => moves.filter((x) => x.color === side && x.class === cls).length;
  const them: Side = user === "white" ? "black" : "white";
  const won = result === (user === "white" ? "1-0" : "0-1");
  const lost = result === (user === "white" ? "0-1" : "1-0");
  return {
    blunders: count(user, "blunder"),
    mistakes: count(user, "mistake"),
    misses: count(user, "miss"),
    theirBlunders: count(them, "blunder"),
    accuracy,
    result: won ? "win" : lost ? "loss" : "draw",
  };
}
