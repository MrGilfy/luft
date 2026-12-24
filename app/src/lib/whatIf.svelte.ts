// "What if …?", the third step of an opening lesson: the opponent leaves the lesson's line with one
// of the moves played most often instead, you find an answer, then a short sentence on why it is
// good and how the game may go on, to click through. Every good answer is right (checked with
// Stockfish beforehand, `data/openings/lesson-deviations.tsv`; no engine runs here), a playable
// one is neither right nor a mistake. Practice: nothing is recorded.

import { Chess } from "chessops/chess";
import { chessgroundDests } from "chessops/compat";
import { makeFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import type { NormalMove } from "chessops/types";
import { standardUci } from "./drill.svelte";
import { fmt, m } from "./i18n";
import type { Deviation, Lesson, Side } from "./ipc";
import { numbered, positionAt, sansOf } from "./openings.svelte";
import { legal } from "./puzzles.svelte";
import { soundFor, sounds } from "./sound";

export type DeviationId = keyof typeof m.openings.lesson.whatIf.says;

/** The words of one entry: the explanation in each voice; what else to know below it; the note at
 *  the lesson's own move and the answer to trying it, where it is bad after this move of theirs. */
export interface DeviationWords {
  standard: string;
  burl: string;
  mila: string;
  also?: string;
  careful?: string;
  avoid?: string;
  /** By move, for others you may try: what is wrong with one to avoid, or what a playable one
   *  leaves on the board. */
  why?: Record<string, string>;
}
export const words = (id: DeviationId): DeviationWords => m.openings.lesson.whatIf.says[id];

/** `list`: the entries to choose from; `auto`: their move is coming; `ask`: your answer;
 *  `answered`: the explanation. */
export type WhatIfPhase = "list" | "auto" | "ask" | "answered";
export type Verdict = "right" | "alsoRight" | "playable" | "avoid" | "wrong" | "wrongShow" | "shown";

/** Pause before their move. */
const THEIR_MS = 700;
/** How long a move stays on the board that is taken back or replaced by the explained one. */
const SHOW_MS = 900;

/** What an answer is worth in an entry. */
export function judge(d: Deviation, uci: string): "right" | "alsoRight" | "playable" | "avoid" | "wrong" {
  if (uci === d.answer) return "right";
  if (d.good.includes(uci)) return "alsoRight";
  if (d.playable.includes(uci)) return "playable";
  return d.avoid.includes(uci) ? "avoid" : "wrong";
}

/** "the Vienna Game", but "Petrov's Defense". */
export const withArticle = (name: string) => (/^Petrov's /.test(name) ? name : `the ${name}`);

/** Where a move of yours leads, when a lesson teaches that position: "you are in the Vienna Game
 *  now", "after 3.e4 d6 you are in the Pirc Defense"; "" for any other move. */
export function leadText(d: Deviation, uci: string): string {
  const lead = d.leads.find((l) => l.by === uci);
  if (!lead) return "";
  const t = m.openings.lesson.whatIf.lead;
  const at = d.before.length + 2;
  const sans = sansOf([...d.before, d.their, uci, ...lead.then]).slice(at);
  const moves = sans.map((s, i) => (i === 0 || (at + i) % 2 === 0 ? numbered(at + i, s) : s)).join(" ");
  const now = lead.then.length === 0;
  if (lead.name === null) return now ? t.backNow : fmt(t.back, { moves });
  return fmt(now ? t.now : t.after, { moves, name: withArticle(lead.name) });
}

/** The whole line of an entry: the lesson's moves, theirs, your answer and how it may go on. */
export const lineOf = (d: Deviation): string[] => [...d.before, d.their, d.answer, ...d.more];

/** The entries after which the lesson's own move at `ply` (moves shown so far) is bad. */
export function carefulAt(lesson: Lesson, ply: number): Deviation[] {
  return lesson.deviations.filter((d) => d.before.length + 2 === ply && d.avoid.includes(lesson.uci[ply - 1]) && !!words(d.id).careful);
}

function sanOf(uci: string[], move: string): string {
  const pos = Chess.default();
  for (const u of uci) {
    const mv = legal(pos, u);
    if (mv) pos.play(mv);
  }
  const mv = legal(pos, move);
  return mv ? numbered(uci.length, makeSan(pos, mv)) : move;
}

class WhatIf {
  lesson = $state.raw<Lesson | null>(null);
  phase = $state<WhatIfPhase>("list");
  index = $state(0);
  /** Moves of the entry's line on the board. */
  ply = $state(0);
  /** The entries answered in this lesson. */
  done = $state<DeviationId[]>([]);
  /** A move shown for a moment. */
  temp = $state<string | null>(null);
  verdict = $state<{ kind: Verdict; san: string; uci: string } | null>(null);
  hintSquare = $state<string | null>(null);
  arrow = $state<[string, string] | null>(null);
  #wrong = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  entries(): Deviation[] {
    return this.lesson?.deviations ?? [];
  }

  entry(): Deviation | null {
    return this.phase === "list" ? null : (this.entries()[this.index] ?? null);
  }

  side(): Side {
    return this.lesson?.side ?? "white";
  }

  /** The list, with nothing answered yet for a lesson just started. */
  open(lesson: Lesson) {
    if (lesson !== this.lesson) this.done = [];
    this.lesson = lesson;
    this.toList();
  }

  toList() {
    this.#clear();
    this.phase = "list";
  }

  close() {
    this.#clear();
    this.phase = "list";
    this.lesson = null;
    this.done = [];
  }

  #clear() {
    clearTimeout(this.#timer);
    this.temp = null;
    this.verdict = null;
    this.hintSquare = null;
    this.arrow = null;
    this.#wrong = 0;
  }

  /** The board just before their move, then the move. */
  start(index: number) {
    const d = this.entries()[index];
    if (!d) return;
    this.#clear();
    this.index = index;
    this.ply = d.before.length;
    this.phase = "auto";
    this.#timer = setTimeout(() => {
      this.#sound(d.before, d.their);
      this.ply = d.before.length + 1;
      this.phase = "ask";
    }, THEIR_MS);
  }

  /** The next entry not answered yet, the most frequent first; null when all are. */
  nextOpen(): number | null {
    const i = this.entries().findIndex((d) => !this.done.includes(d.id));
    return i < 0 ? null : i;
  }

  next() {
    const i = this.nextOpen();
    if (i === null) this.toList();
    else this.start(i);
  }

  #played(): string[] {
    const d = this.entry();
    return d ? lineOf(d).slice(0, this.ply) : [];
  }

  #position(): Chess {
    const pos = Chess.default();
    for (const u of this.#played()) {
      const mv = legal(pos, u);
      if (mv) pos.play(mv);
    }
    return pos;
  }

  /** The board; in the list the lesson's first position. */
  board(): { fen: string; last?: [string, string]; turn: Side; check: boolean } {
    const pos = this.#position();
    let last = this.#played().at(-1);
    if (this.temp) {
      const mv = legal(pos, this.temp);
      if (mv) pos.play(mv);
      last = this.temp;
    }
    if (this.phase === "list" && this.lesson) {
      const b = positionAt(this.lesson.uci, this.entries()[0]?.before.length ?? 0);
      return { ...b, check: false };
    }
    return { fen: makeFen(pos.toSetup()), last: last ? [last.slice(0, 2), last.slice(2, 4)] : undefined, turn: pos.turn, check: pos.isCheck() };
  }

  dests(): Map<string, string[]> {
    if (this.phase !== "ask" || this.temp) return new Map();
    return chessgroundDests(this.#position()) as Map<string, string[]>;
  }

  #sound(before: string[], uci: string) {
    const pos = Chess.default();
    for (const u of before) {
      const mv = legal(pos, u);
      if (mv) pos.play(mv);
    }
    const mv = legal(pos, uci);
    if (mv) sounds.play(soundFor(makeSan(pos, mv)));
  }

  /** The answer to your move, in words. */
  said(): string {
    const d = this.entry();
    const v = this.verdict;
    if (!v || !d) return "";
    const t = m.openings.lesson.whatIf;
    const fill = { san: v.san, better: this.answerSan(), lead: leadText(d, v.uci) };
    const w = words(d.id);
    const why = w.why?.[v.san.replace(/^\d+[.…]/, "")];
    if (v.kind === "avoid") return fmt(why ?? w.avoid ?? t.wrong, fill);
    if (v.kind === "playable" && why) return `${fmt(t.playable, fill)} ${why}`;
    if (!fill.lead) return fmt(d.own.includes(v.uci) ? t.ownRight : t[v.kind], fill);
    if (v.kind === "alsoRight") return fmt(d.leads.find((l) => l.by === v.uci)?.weaker ? t.leadWeaker : t.leadRight, fill);
    // The explanation itself says how the way back into the lesson goes.
    const back = d.leads.find((l) => l.by === v.uci)?.name === null;
    return back ? fmt(t[v.kind], fill) : `${fmt(t[v.kind], fill)} ${fill.lead[0].toUpperCase()}${fill.lead.slice(1)}.`;
  }

  /** "4.d3": your answer as the panel names it. */
  answerSan(): string {
    const d = this.entry();
    return d ? sanOf([...d.before, d.their], d.answer) : "";
  }

  /** Your answer on the board. */
  play(orig: string, dest: string, promotion?: string) {
    const d = this.entry();
    if (this.phase !== "ask" || this.temp || !d) return;
    const pos = this.#position();
    const mv = legal(pos, orig + dest + (promotion ?? ""));
    if (!mv) return;
    const uci = standardUci(pos, mv as NormalMove);
    const san = numbered(this.ply, makeSan(pos, mv));
    const kind = judge(d, uci);
    sounds.play(soundFor(san));
    this.hintSquare = null;
    if (kind === "right") {
      this.#answered({ kind: this.arrow ? "shown" : "right", san, uci });
      return;
    }
    this.temp = uci;
    if (kind === "alsoRight") {
      this.arrow = null;
      this.#timer = setTimeout(() => {
        this.temp = null;
        this.#answered({ kind, san, uci });
      }, SHOW_MS);
      this.verdict = { kind, san, uci };
      return;
    }
    if (kind !== "playable") {
      sounds.play("wrong");
      this.#wrong++;
    }
    // The second miss shows the answer; a move to avoid always gets its reason.
    const show = this.#wrong > 1 && kind !== "playable";
    if (show) this.arrow = [d.answer.slice(0, 2), d.answer.slice(2, 4)];
    this.verdict = { kind: kind === "wrong" && show ? "wrongShow" : kind, san, uci };
    this.#timer = setTimeout(() => (this.temp = null), SHOW_MS);
  }

  #answered(verdict: { kind: Verdict; san: string; uci: string }) {
    const d = this.entry();
    if (!d) return;
    this.arrow = null;
    this.hintSquare = null;
    this.verdict = verdict;
    this.ply = d.before.length + 2;
    this.phase = "answered";
    if (!this.done.includes(d.id)) this.done = [...this.done, d.id];
  }

  /** First the piece, then the move. */
  hint() {
    const d = this.entry();
    if (this.phase !== "ask" || this.temp || !d) return;
    if (!this.hintSquare && !this.arrow) this.hintSquare = d.answer.slice(0, 2);
    else this.show();
  }

  /** The answer as an arrow; play it to go on. */
  show() {
    const d = this.entry();
    if (this.phase !== "ask" || this.temp || !d) return;
    this.hintSquare = null;
    this.verdict = null;
    this.arrow = [d.answer.slice(0, 2), d.answer.slice(2, 4)];
  }

  /** After the answer: through the moves that may follow, back to the position before theirs. */
  goTo(ply: number) {
    const d = this.entry();
    if (this.phase !== "answered" || !d) return;
    this.ply = Math.max(d.before.length, Math.min(lineOf(d).length, ply));
  }
}

export const whatIf = new WhatIf();
