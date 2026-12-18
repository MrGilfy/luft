// Coaches as the voice of the review's explanations: Burl and Mila. The facts and their sentences
// stay those of the move explanations (`explain.ts`); a coach only swaps the templates for its own
// versions with the same placeholders (`m.coaches.<id>`). Every choice is fixed by the game and the
// move, so a move always reads the same, and no variant repeats within a game while another is
// left.
//
// Mila, the coach for beginners (docs/beginner-coach-plan.md), adds three things: the chess terms
// in her sentences are marked, and each is explained once per game in a box below them (at most
// two boxes a move); the better move is said as a move button ("Better was …"); and a move gets at
// most three short sentences.

import { sentences, type Segment, type Sentence, type Voicing } from "./explain";
import type { Fact, MoveClassId, Side, Voice } from "./ipc";
import { fmt, m } from "./i18n";

/** The coaches; the plain standard tone is no coach ("No coach" in Settings). */
export type CoachId = "burl" | "mila";

/** The choices in their order: Burl, Mila, no coach (Settings → Review, the setup). */
export const VOICES: readonly Voice[] = ["burl", "mila", "standard"];

/** Whose move the coach talks about: yours, or your opponent's. */
export type Who = "you" | "them";

/** What sets a coach apart beyond its words. */
interface Manner {
  /** "Less certain" remarks a game. */
  hunches: number;
  /** Sentences a move gets at most, the better move included. */
  most: number;
  /** Says the better move after a mistake. */
  better: boolean;
  /** Explains the chess terms in boxes. */
  terms: boolean;
}

const MANNER: Record<CoachId, Manner> = {
  burl: { hunches: 2, most: Infinity, better: false, terms: false },
  mila: { hunches: 1, most: 3, better: true, terms: true },
};

/** Burl's "Less certain" remarks a game (kept for the tests and the docs). */
export const HUNCHES = MANNER.burl.hunches;

/** The coach's portrait, served from `public/coaches/`. */
export const portrait = (coach: CoachId) => `coaches/${coach}.svg`;

/** A coach's lines by key; `positional.<name>` keys sit in a group of their own. */
type Lines = { readonly [key: string]: readonly string[] | Lines | undefined };

/** The variants for a key such as `hanging` or `positional.leftWith`. */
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

/** A coach's voice through one game: for each template a variant from the game's own order, the
 *  next one each time the template is used again. */
export class GameVoice implements Voicing {
  /** Whose move is being explained; `null` when your side is unknown: the standard tone. */
  who: Who | null = null;
  private uses = new Map<string, number>();
  private picked = new Map<string, string>();

  constructor(
    private readonly game: number,
    private readonly coach: CoachId = "burl",
  ) {}

  /** The next variant of one of the coach's own lines (the better move, …), by the same rule. */
  line(lines: readonly string[], slot: string): string {
    const n = this.uses.get(slot) ?? 0;
    this.uses.set(slot, n + 1);
    return lines[(hash(`${this.game}:${slot}`) + n) % lines.length];
  }

  pick(key: string, standard: string): string {
    if (!this.who) return standard;
    const lines = linesFor(m.coaches[this.coach][this.who] as unknown as Lines, key);
    if (!lines?.length) return standard;
    const slot = `${this.who}.${key}`;
    const line = lines[(hash(`${this.game}:${slot}`) + (this.uses.get(slot) ?? 0)) % lines.length];
    this.picked.set(line, slot);
    return line;
  }

  used(template: string): boolean {
    const slot = this.picked.get(template);
    if (!slot) return false;
    this.uses.set(slot, (this.uses.get(slot) ?? 0) + 1);
    return true;
  }
}

/** A move of the game as the review rates it. */
export interface RatedMove {
  ply: number;
  color: Side;
  class: MoveClassId;
}

/** A chess term explained below a move's sentences. */
export interface TermNote {
  term: TermId;
  name: string;
  note: string;
}

/** What a coach says in a game: the sentences of each explained move, its rare word after some of
 *  your good moves, and (Mila) the terms explained at each move. */
export interface Voiced {
  coach: CoachId;
  said: Map<number, Sentence[]>;
  quiet: Map<number, string>;
  notes: Map<number, TermNote[]>;
}

/** Good moves that may get a rare word; never Book or Forced, and Brilliant and Great have
 *  their explanation. */
const QUIET: readonly MoveClassId[] = ["best", "excellent", "good"];

/** Mistakes, after which Mila says the better move. */
const PROBLEMS: readonly MoveClassId[] = ["inaccuracy", "mistake", "miss", "blunder"];

export interface VoiceOptions {
  coach?: CoachId;
  /** The engine's better move after a mistake (SAN), for Mila. */
  better?: (ply: number) => string | null;
}

/** A coach through a game, move by move in order (the order fixes the variants). `user`: your
 *  side, `null` when unknown (then the coach keeps quiet and the standard tone is used). */
export function voiceGame(game: number, user: Side | null, moves: readonly RatedMove[], facts: (ply: number) => Fact[], options: VoiceOptions = {}): Voiced {
  const coach = options.coach ?? "burl";
  const manner = MANNER[coach];
  const voice = new GameVoice(game, coach);
  const said = new Map<number, Sentence[]>();
  const better = (mv: RatedMove) => (manner.better && user && PROBLEMS.includes(mv.class) ? (options.better?.(mv.ply) ?? null) : null);
  // Room for the facts' sentences: what is left after the better move.
  const room = (mv: RatedMove) => manner.most - (better(mv) ? 1 : 0);
  const hunches = user ? fewHunches(game, user, moves, facts, manner.hunches, room) : null;
  const sorted = [...moves].sort((a, b) => a.ply - b.ply);
  for (const mv of sorted) {
    const all = facts(mv.ply);
    const f = hunches && !hunches.has(mv.ply) ? all.filter((x) => x.kind !== "positional") : all;
    if (!f.length) continue;
    voice.who = user ? (mv.color === user ? "you" : "them") : null;
    let out = sentences(f, mv.color, mv.class, voice);
    if (voice.who && manner.most < Infinity) {
      out = out.slice(0, room(mv));
      const san = better(mv);
      // Not when the sentences already name it (a missed capture names its own move).
      if (san && !out.some((s) => s.segments.some((seg) => "move" in seg && seg.san === san))) {
        const lines = m.coaches.mila.better[voice.who];
        const template = voice.line(lines, `better.${voice.who}`);
        out = [...out, { segments: betterSegments(template, san), line: null, coach: true }];
      }
    }
    said.set(mv.ply, out);
  }
  const notes = manner.terms && user ? explainTerms(sorted, said) : new Map<number, TermNote[]>();
  return { coach, said, quiet: user ? quietWords(game, moves.filter((x) => x.color === user && QUIET.includes(x.class)), coach) : new Map(), notes };
}

/** "Better was {better}." with the move as its own segment. */
function betterSegments(template: string, san: string): Segment[] {
  const at = template.indexOf("{better}");
  const before = template.slice(0, at);
  const after = template.slice(at + "{better}".length);
  return [{ text: before }, { better: true, san }, { text: after }].filter((s) => !("text" in s) || s.text) as Segment[];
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

/** How each term is found in a sentence. Checked in this order; a later term never overlaps an
 *  earlier one. The words are the catalog's (`m.explain`, `m.coaches.mila`). */
const TERMS = {
  pinBreaks: /\bpin that breaks\b/i,
  discovered: /\bdiscovered (?:attack|check)\b/i,
  removesDefender: /\bremoval of the defender\b/i,
  doubleAttack: /\bdouble attack\b/i,
  backRank: /\bback-rank mate\b/i,
  mateIn: /\b(?:forced mate|mate in (?:one|\d+)|mates? by force)\b/i,
  sacrifice: /\b(?:sacrifice|on purpose)\b/i,
  initiative: /\binitiative\b/i,
  fork: /\bfork\b/i,
  pin: /\bpin(?:s|ned)?\b/i,
  skewer: /\bskewer\b/i,
  trapped: /\btrapped\b/i,
  hanging: /\b(?:hanging|unprotected)\b/i,
  exchange: /\bthe exchange\b/i,
  pawnsWorth: /\bpawns' worth\b/i,
  promotion: /\bpromot(?:es|ed|ion|e)\b/i,
  stalemate: /\bstalemate\b/i,
  deadDraw: /\b(?:too little|not enough) material\b/i,
  advantage: /\badvantage\b/i,
  isolated: /\bisolated\b/i,
  doubled: /\bdoubled\b/i,
  passed: /\bpassed [a-h]-pawn\b/i,
  bishopPair: /\bbishop pair\b/i,
  badBishop: /\bbad (?:light|dark)-squared bishop\b/i,
  openFile: /\bopen [a-h]-file\b/i,
  kingCover: /\bfewer pawns in front of the king\b/i,
  score: /(?:[+−]\d+\.\d|#−?\d+)\b/,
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
          if (!("text" in seg) || "term" in seg) return [seg];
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

// ---------- Rare words and the closing line ----------

/** About one good move in five to ten gets a word: the first within the
 *  first six, then each after a gap of five to ten, all fixed by the game. The lines go round
 *  in the game's own order. */
export function quietWords(game: number, good: readonly RatedMove[], coach: CoachId = "burl"): Map<number, string> {
  const lines = m.coaches[coach].quiet;
  const out = new Map<number, string>();
  const sorted = [...good].sort((a, b) => a.ply - b.ply);
  let next = hash(`${game}:quiet:first`) % 6;
  for (let i = 0, k = 0; i < sorted.length; i++) {
    if (i !== next) continue;
    out.set(sorted[i].ply, lines[(hash(`${game}:quiet`) + k) % lines.length]);
    k++;
    next += 5 + (hash(`${game}:quiet:${k}`) % 6);
  }
  return out;
}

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
