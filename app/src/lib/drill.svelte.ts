// The drill of the Openings screen: you play a
// learned line from the first move as the side you learned it as. The other side's moves come
// from the line by themselves; yours you find. A wrong move is taken back and an arrow shows the
// line's move: play it to go on. Hints: first the piece, then the move. A run without a wrong
// move or help moves the line up (1, 3, 7, 21, 60 days); anything else brings it back tomorrow,
// from the start. Optionally 5 more moves against Stockfish afterwards
// (Settings → Openings), judged like Retry; they do not change the line's repetition.

import { castlingSide, Chess, type Position } from "chessops/chess";
import { chessgroundDests } from "chessops/compat";
import { makeFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import { makeSquare, makeUci, parseUci } from "chessops/util";
import type { NormalMove } from "chessops/types";
import { ipc, type LearnedLine, type MoveClassId, type Side } from "./ipc";
import { isDue, isMine, toMove } from "./openings.svelte";
import { legal } from "./puzzles.svelte";
import { settings } from "./settings.svelte";
import { soundFor, sounds } from "./sound";

export type Phase = "auto" | "ask" | "wrong" | "playon" | "thinking" | "done";
export type CardState = "pending" | "now" | "solved" | "mistake" | "hint" | "failed";
export type Result = "solved" | "mistake" | "hint" | "failed";

/** Moves of yours against Stockfish after the line. */
export const PLAY_ON_MOVES = 5;
/** Pause before the other side's move. */
const REPLY_MS = 450;
/** How long a wrong move stays on the board before it is taken back. */
const WRONG_MS = 650;

/** A run's result: the move shown beats a hint beats a wrong move. */
export function resultOf(shown: boolean, hints: number, mistakes: number): Result {
  return shown ? "failed" : hints > 0 ? "hint" : mistakes > 0 ? "mistake" : "solved";
}

/** The plies of a line that are yours (0-based). */
export function yourPlies(n: number, side: Side): number[] {
  return Array.from({ length: n }, (_, i) => i).filter((i) => isMine(i, side));
}

/** Standard UCI (castling as e1g1, as the line and Stockfish have it): chessops writes castling
 *  as the king onto its rook. */
export function standardUci(pos: Position, move: NormalMove): string {
  const side = castlingSide(pos, move);
  if (!side) return makeUci(move);
  const from = makeSquare(move.from);
  return from + (side === "h" ? "g" : "c") + from[1];
}

/** A move after the line: yours or Stockfish's. */
export interface Extra {
  uci: string;
  san: string;
  engine: boolean;
}

/** A lesson's Try phase (docs/opening-lessons-plan.md): practice, nothing is recorded and
 *  nothing is played on. A wrong move first gets the lesson's sentence for that move as the hint;
 *  a second one the arrow. */
export interface Practice {
  /** The lesson's sentence for the move at this ply, if it has one. */
  sentence: (ply: number) => string | null;
  /** Called when the line is played to its end. */
  onDone: () => void;
}

interface Feedback {
  tone: "ok" | "bad" | "wait" | null;
  /** What to say, filled in by the screen from the catalog. */
  kind: "fine" | "wrong" | "remember" | "weak" | "thinking" | "engineError" | null;
  /** The lesson's sentence ("remember"). */
  text?: string;
  san?: string;
  better?: string;
  cls?: MoveClassId | null;
}

class DrillStore {
  /** The lines of this session (due ones, or the one picked) and the one being played. */
  queue = $state<LearnedLine[]>([]);
  index = $state(0);
  phase = $state<Phase>("done");
  /** Moves of the line played so far. */
  ply = $state(0);
  extra = $state<Extra[]>([]);
  /** A move shown on the board for a moment (a wrong one, or yours while Stockfish judges it). */
  temp = $state<string | null>(null);
  cards = $state<Record<number, CardState>>({});
  mistakes = $state(0);
  hints = $state(0);
  shown = $state(false);
  /** Hint 1: the piece to move; hint 2 or a wrong move: the arrow. */
  hintSquare = $state<string | null>(null);
  arrow = $state<[string, string] | null>(null);
  feedback = $state<Feedback>({ tone: null, kind: null });
  /** The line after this run (its new due date), from the backend. */
  after = $state<LearnedLine | null>(null);
  result = $state<Result | null>(null);
  playedOn = $state(false);
  /** The line was due when the run started (else it is practice). */
  wasDue = $state(true);
  /** A lesson's Try phase: nothing recorded (see `Practice`). */
  practice = $state.raw<Practice | null>(null);
  /** Wrong moves at the move now asked for (a lesson shows the arrow at the second). */
  #wrongHere = 0;
  error = $state<string | null>(null);

  #startedAt = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #onSaved: ((l: LearnedLine) => void) | null = null;

  line(): LearnedLine | null {
    return this.queue[this.index] ?? null;
  }

  active(): boolean {
    return this.line() !== null;
  }

  side(): Side {
    return (this.line()?.side ?? "white") as Side;
  }

  /** Every move on the board, in UCI: the line so far, then the moves after it. */
  played(): string[] {
    const l = this.line();
    return [...(l?.moves.slice(0, this.ply) ?? []), ...this.extra.map((x) => x.uci)];
  }

  #position(): Chess {
    const pos = Chess.default();
    for (const u of this.played()) {
      const m = parseUci(u);
      if (m) pos.play(m);
    }
    return pos;
  }

  /** The board: the position, with the move shown for a moment on top. */
  board(): { fen: string; last?: [string, string]; turn: Side; check: boolean } {
    const pos = this.#position();
    const moves = this.played();
    let last = moves.at(-1);
    if (this.temp) {
      const m = legal(pos, this.temp);
      if (m) pos.play(m);
      last = this.temp;
    }
    return { fen: makeFen(pos.toSetup()), last: last ? [last.slice(0, 2), last.slice(2, 4)] : undefined, turn: pos.turn, check: pos.isCheck() };
  }

  /** Legal moves when it is your turn to move. */
  dests(): Map<string, string[]> {
    if (!["ask", "wrong", "playon"].includes(this.phase) || this.temp) return new Map();
    const pos = this.#position();
    if (pos.turn !== this.side()) return new Map();
    return chessgroundDests(pos) as Map<string, string[]>;
  }

  /** The line's move now asked for. */
  expected(): string | null {
    const l = this.line();
    return l && this.ply < l.moves.length ? l.moves[this.ply] : null;
  }

  /** San of the line's moves (from the start position). */
  lineSan(): string[] {
    const l = this.line();
    if (!l) return [];
    const pos = Chess.default();
    return l.moves.map((u) => {
      const m = parseUci(u)!;
      const san = makeSan(pos, m);
      pos.play(m);
      return san;
    });
  }

  /** Your moves in the line: their number and how far you got. */
  progress(): { done: number; total: number; current: number } {
    const l = this.line();
    const mine = yourPlies(l?.moves.length ?? 0, this.side());
    const done = mine.filter((i) => i < this.ply).length;
    return { done, total: mine.length, current: Math.min(done + 1, mine.length) };
  }

  /** Starts a session with `lines`, from `index`. `onSaved` gets each line after its run. */
  start(lines: LearnedLine[], index = 0, onSaved: (l: LearnedLine) => void = () => {}) {
    this.practice = null;
    this.queue = lines;
    this.#onSaved = onSaved;
    this.#begin(index);
  }

  /** A lesson's Try phase: `line` (a line not on the list needs no id) as practice. */
  startPractice(line: LearnedLine, practice: Practice) {
    this.practice = practice;
    this.queue = [line];
    this.#onSaved = null;
    this.#begin(0);
  }

  /** The same line again (practice: it moves up only when due). */
  again() {
    this.#begin(this.index);
  }

  /** The next line of the session that is still due, if any. */
  nextDue(now = Date.now()): number | null {
    for (let i = 1; i <= this.queue.length; i++) {
      const j = (this.index + i) % this.queue.length;
      if (j !== this.index && isDue(this.queue[j], now)) return j;
    }
    return null;
  }

  next() {
    const j = this.nextDue();
    if (j !== null) this.#begin(j);
  }

  stop() {
    clearTimeout(this.#timer);
    this.queue = [];
    this.index = 0;
    this.phase = "done";
    this.practice = null;
  }

  #begin(index: number) {
    clearTimeout(this.#timer);
    this.index = index;
    this.ply = 0;
    this.extra = [];
    this.temp = null;
    this.mistakes = 0;
    this.hints = 0;
    this.shown = false;
    this.hintSquare = null;
    this.arrow = null;
    this.feedback = { tone: null, kind: null };
    this.after = null;
    this.result = null;
    this.playedOn = false;
    this.wasDue = this.line() ? isDue(this.line()!, Date.now()) : true;
    this.error = null;
    this.#wrongHere = 0;
    this.cards = Object.fromEntries(yourPlies(this.line()?.moves.length ?? 0, this.side()).map((i) => [i, "pending" as CardState]));
    this.#startedAt = Date.now();
    this.#continue();
  }

  /** After a move: the other side's move from the line, your turn, or the end of the line. */
  #continue() {
    const l = this.line();
    if (!l) return;
    if (this.ply >= l.moves.length) {
      void this.#lineDone();
      return;
    }
    if (toMove(this.ply) !== this.side()) {
      this.phase = "auto";
      this.#timer = setTimeout(() => {
        this.#step(l.moves[this.ply]);
        this.ply++;
        this.#continue();
      }, REPLY_MS);
      return;
    }
    this.phase = "ask";
    if (this.cards[this.ply] === "pending") this.cards[this.ply] = "now";
  }

  #step(uci: string, last = false) {
    const pos = this.#position();
    const m = legal(pos, uci);
    if (m) sounds.play(soundFor(makeSan(pos, m), last));
  }

  /** Your move on the board. */
  play(orig: string, dest: string, promotion?: string) {
    const pos = this.#position();
    const move = legal(pos, orig + dest + (promotion ?? ""));
    if (!move) return;
    const uci = standardUci(pos, move as NormalMove);
    const san = makeSan(pos, move);
    if (this.phase === "playon") {
      void this.#playOn(uci, san);
      return;
    }
    if (this.phase !== "ask" && this.phase !== "wrong") return;
    const want = this.expected();
    if (!want) return;
    // Castling may come as the king onto its rook; compare the normalized moves.
    const wanted = legal(pos, want);
    if (wanted && standardUci(pos, wanted as NormalMove) === uci) {
      sounds.play(soundFor(san));
      if (this.cards[this.ply] === "now") this.cards[this.ply] = "solved";
      this.ply++;
      this.#wrongHere = 0;
      this.arrow = null;
      this.hintSquare = null;
      this.feedback = { tone: "ok", kind: "fine", san };
      this.#continue();
      return;
    }
    this.mistakes++;
    if (this.cards[this.ply] === "now") this.cards[this.ply] = "mistake";
    sounds.play(soundFor(san));
    sounds.play("wrong");
    this.temp = uci;
    this.phase = "wrong";
    this.#wrongHere++;
    const better = wanted ? makeSan(pos, wanted) : want;
    const sentence = this.practice?.sentence(this.ply) ?? null;
    if (this.practice && sentence && this.#wrongHere === 1 && !this.arrow) {
      // A lesson: first the reason the line's move is played, then (a second miss) the arrow.
      this.hintSquare = null;
      this.feedback = { tone: "bad", kind: "remember", san, text: sentence };
    } else {
      this.arrow = [want.slice(0, 2), want.slice(2, 4)];
      this.hintSquare = null;
      this.feedback = { tone: "bad", kind: "wrong", san, better };
    }
    this.#timer = setTimeout(() => (this.temp = null), WRONG_MS);
  }

  /** Hint: first the piece, then the move (which counts as shown). */
  hint() {
    if (this.phase === "playon") {
      void this.#engineHint();
      return;
    }
    if (this.phase !== "ask" && this.phase !== "wrong") return;
    const want = this.expected();
    if (!want) return;
    if (!this.hintSquare && !this.arrow) {
      this.hints++;
      this.hintSquare = want.slice(0, 2);
      if (this.cards[this.ply] === "now" || this.cards[this.ply] === "mistake") this.cards[this.ply] = "hint";
      return;
    }
    this.showMove();
  }

  /** Shows the line's move as an arrow; play it to go on. */
  showMove() {
    if (this.phase !== "ask" && this.phase !== "wrong") return;
    const want = this.expected();
    if (!want) return;
    this.shown = true;
    this.cards[this.ply] = "failed";
    this.hintSquare = null;
    this.arrow = [want.slice(0, 2), want.slice(2, 4)];
  }

  async #lineDone() {
    const l = this.line();
    if (!l) return;
    this.result = resultOf(this.shown, this.hints, this.mistakes);
    if (this.practice) {
      // A lesson records nothing and does not play on.
      sounds.play(this.result === "solved" ? "correct" : "end");
      this.phase = "done";
      this.practice.onDone();
      return;
    }
    this.playedOn = settings.value.openings.play_on;
    sounds.play(this.result === "solved" ? "correct" : "end");
    try {
      const saved = await ipc.learnedFinish({
        line_id: l.id,
        result: this.result,
        mistakes: this.mistakes,
        hints: this.hints + (this.shown ? 1 : 0),
        seconds: Math.round((Date.now() - this.#startedAt) / 1000),
        played_on: this.playedOn,
      });
      if (saved) {
        this.after = saved;
        this.queue[this.index] = saved;
        this.#onSaved?.(saved);
      }
    } catch (e) {
      this.error = String(e);
    }
    if (!this.playedOn) {
      this.phase = "done";
      return;
    }
    this.arrow = null;
    this.hintSquare = null;
    this.feedback = { tone: null, kind: null };
    this.phase = "playon";
    // A line learned before it ended with your move: Stockfish answers first.
    if (this.#position().turn !== this.side()) await this.#engineMove(null, null);
  }

  /** Your moves after the line so far. */
  playOnDone(): number {
    return this.extra.filter((x) => !x.engine).length;
  }

  async #playOn(uci: string, san: string) {
    const before = this.played();
    this.temp = uci;
    this.arrow = null;
    sounds.play(soundFor(san));
    await this.#engineMove(uci, san, before);
  }

  /** Asks Stockfish: judges your move `uci` (if any), then its reply when more moves follow. */
  async #engineMove(uci: string | null, san: string | null, before = this.played()) {
    this.phase = "thinking";
    this.feedback = { tone: "wait", kind: "thinking" };
    const wantReply = this.playOnDone() + (uci ? 1 : 0) < PLAY_ON_MOVES;
    try {
      const step = await ipc.openingPlayOn(before, uci, wantReply, Math.floor(Math.random() * 1_000_000));
      this.temp = null;
      if (!step) throw new Error("no answer");
      if (uci && san) {
        if (!step.accepted) {
          sounds.play("wrong");
          const pos = this.#position();
          const best = step.best ? legal(pos, step.best) : undefined;
          this.arrow = step.best ? [step.best.slice(0, 2), step.best.slice(2, 4)] : null;
          this.feedback = { tone: "bad", kind: "weak", san, cls: step.class, better: best ? makeSan(pos, best) : undefined };
          this.phase = "playon";
          return;
        }
        this.extra = [...this.extra, { uci, san, engine: false }];
        this.feedback = { tone: "ok", kind: "fine", san, cls: step.class };
      }
      if (this.playOnDone() >= PLAY_ON_MOVES || !step.reply) {
        this.phase = "done";
        return;
      }
      const reply = step.reply;
      this.#timer = setTimeout(() => {
        const pos = this.#position();
        const m = legal(pos, reply);
        if (m) {
          const replySan = makeSan(pos, m);
          sounds.play(soundFor(replySan));
          this.extra = [...this.extra, { uci: standardUci(pos, m as NormalMove), san: replySan, engine: true }];
        }
        this.phase = pos.isEnd() ? "done" : "playon";
      }, REPLY_MS);
    } catch (e) {
      this.temp = null;
      this.error = String(e);
      this.feedback = { tone: "bad", kind: "engineError" };
      this.phase = "done";
    }
  }

  async #engineHint() {
    try {
      const step = await ipc.openingPlayOn(this.played(), null, true, 0);
      if (step?.reply) this.arrow = [step.reply.slice(0, 2), step.reply.slice(2, 4)];
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Design checks (dev only): the line played to its end without mistakes. */
  devSkip() {
    const l = this.line();
    if (!l || !import.meta.env.DEV) return;
    clearTimeout(this.#timer);
    this.ply = l.moves.length;
    for (const k of Object.keys(this.cards)) this.cards[Number(k)] = "solved";
    void this.#lineDone();
  }

  /** Ends playing on. */
  finish() {
    clearTimeout(this.#timer);
    this.temp = null;
    this.arrow = null;
    this.phase = "done";
  }
}

export const drill = new DrillStore();
