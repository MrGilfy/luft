// A coach as the voice of the review's explanations: Burl. The facts and their sentences
// stay those of the move explanations (`explain.ts`); a coach only swaps the templates for his own versions with the same
// placeholders (`m.coaches.burl`). Every choice is fixed by the game and the move, so a move
// always reads the same, and no variant repeats within a game while another is left.

import { sentences, type Sentence, type Voicing } from "./explain";
import type { Fact, MoveClassId, Side } from "./ipc";
import { fmt, m } from "./i18n";

/** Whose move the coach talks about: yours, or your opponent's. */
export type Who = "you" | "them";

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

/** Burl's voice through one game: for each template a variant from the game's own order, the
 *  next one each time the template is used again. */
export class GameVoice implements Voicing {
  /** Whose move is being explained; `null` when your side is unknown: the standard tone. */
  who: Who | null = null;
  private uses = new Map<string, number>();
  private picked = new Map<string, string>();

  constructor(private readonly game: number) {}

  pick(key: string, standard: string): string {
    if (!this.who) return standard;
    const lines = linesFor(m.coaches.burl[this.who] as unknown as Lines, key);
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

/** What Burl says in a game: the sentences of each explained move, and his rare word after
 *  some of your good moves. */
export interface Voiced {
  said: Map<number, Sentence[]>;
  quiet: Map<number, string>;
}

/** Good moves that may get a grudging word; never Book or Forced, and Brilliant and Great have
 *  their explanation. */
const QUIET: readonly MoveClassId[] = ["best", "excellent", "good"];

/** Burl through a game, move by move in order (the order fixes the variants). `user`: your
 *  side, `null` when unknown (then he keeps quiet and the standard tone is used). */
export function voiceGame(game: number, user: Side | null, moves: readonly RatedMove[], facts: (ply: number) => Fact[]): Voiced {
  const voice = new GameVoice(game);
  const said = new Map<number, Sentence[]>();
  const hunches = user ? fewHunches(game, user, moves, facts) : null;
  for (const mv of [...moves].sort((a, b) => a.ply - b.ply)) {
    const all = facts(mv.ply);
    const f = hunches && !hunches.has(mv.ply) ? all.filter((x) => x.kind !== "positional") : all;
    if (!f.length) continue;
    voice.who = user ? (mv.color === user ? "you" : "them") : null;
    said.set(mv.ply, sentences(f, mv.color, mv.class, voice));
  }
  return { said, quiet: user ? quietWords(game, moves.filter((x) => x.color === user && QUIET.includes(x.class))) : new Map() };
}

/** The positional remarks ("Less certain") he keeps in a game: at most two,
 *  of your moves first, then of your opponent's; which ones is fixed by the game. The others
 *  are left out in his voice (it never leaves a move without a sentence: a positional remark
 *  always follows another fact). */
export const HUNCHES = 2;

function fewHunches(game: number, user: Side, moves: readonly RatedMove[], facts: (ply: number) => Fact[]): Set<number> {
  const order = (side: (c: Side) => boolean) =>
    moves
      .filter((x) => side(x.color) && facts(x.ply).some((f) => f.kind === "positional"))
      .map((x) => x.ply)
      .sort((a, b) => hash(`${game}:hunch:${a}`) - hash(`${game}:hunch:${b}`) || a - b);
  return new Set([...order((c) => c === user), ...order((c) => c !== user)].slice(0, HUNCHES));
}

/** About one good move in five to ten gets a word: the first within the
 *  first six, then each after a gap of five to ten, all fixed by the game. The lines go round
 *  in the game's own order. */
export function quietWords(game: number, good: readonly RatedMove[]): Map<number, string> {
  const lines = m.coaches.burl.quiet;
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

/** Burl's one closing line for the overview, from your numbers (null when your side is
 *  unknown). The first that fits: two or more blunders of yours; a game without blunders,
 *  mistakes and misses (a high accuracy said as such); a win against more blunders than yours;
 *  else the result. */
export function closingLine(game: number, n: GameNumbers | null): string | null {
  if (!n) return null;
  const c = m.coaches.burl.closing;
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
