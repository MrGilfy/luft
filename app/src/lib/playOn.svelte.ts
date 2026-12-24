// Playing on from a mistake in the review of a finished game: the better move is on the board and
// you play 8 moves on against Stockfish. A fixed goal, no clock, no rating, nothing is saved.
// A move from a Mistake on is taken back, with the coach's reason where one is sure; Inaccuracies go
// on. Whether the goal is reached is judged once, after the last move.
//
// Only in the review, and never while Play is open (docs/fair-play.md, rule 1): the button is gone
// then, a running exercise ends, and the backend refuses as well.

import { chessgroundDests } from "chessops/compat";
import { app } from "./app.svelte";
import type { Score } from "./board/eval";
import { whyTakenBack, type CoachId, type TermNote } from "./coach";
import { engine } from "./engine.svelte";
import type { Sentence } from "./explain";
import { ipc, type DrawReason, type ReviewPlayStep, type Side } from "./ipc";
import { moveFrom, review, setupPosition, type Node } from "./review.svelte";
import { settings } from "./settings.svelte";
import { soundFor, sounds } from "./sound";

/** Your moves in an exercise. */
export const MOVES = 8;
/** How long a move taken back stays on the board. */
export const BACK_MS = 1100;
/** Stockfish's answer comes no sooner than this after your move. */
export const REPLY_MS = 450;
/** From this try at the same move on, an arrow shows the better one. */
export const ARROW_FROM = 2;

/** A move that lost more than this is named when the goal is missed, at most three of them. */
export const COSTLY = 0.02;

/** What you play for, by your chances where the exercise starts. */
export type Goal = "keep" | "level" | "hold";

/** The limits, in expected points (your chances of winning; a draw counts half). */
export const LIMITS = {
  /** From here on you have an advantage to keep. */
  advantage: 0.6,
  /** It is kept with at least this much left and no more than `keepLoss` given away. */
  keepFloor: 0.55,
  keepLoss: 0.2,
  /** Below this you stand worse. */
  worse: 0.4,
  /** Level and worse positions: no more than this given away. */
  levelLoss: 0.1,
  holdLoss: 0.15,
  /** Below this, or this many centipawns down, the position is lost: no exercise. */
  lost: 0.25,
  lostCp: -400,
} as const;

/** The goal for a position with expected points `ep` and Stockfish's evaluation `score` (both from
 *  your view); null where it is lost. */
export function goalOf(ep: number, score: Score | null): Goal | null {
  if (ep < LIMITS.lost || (score && (score.kind === "mate" ? score.value < 0 : score.value <= LIMITS.lostCp))) return null;
  return ep >= LIMITS.advantage ? "keep" : ep >= LIMITS.worse ? "level" : "hold";
}

/** Whether the goal is reached with `end` expected points after a start with `start`. */
export function reached(goal: Goal, start: number, end: number): boolean {
  // Points are compared as whole percents, the way they are told.
  const lost = Math.round((start - end) * 100);
  if (goal === "keep") return lost <= LIMITS.keepLoss * 100 && Math.round(end * 100) >= Math.round(LIMITS.keepFloor * 100);
  return lost <= (goal === "level" ? LIMITS.levelLoss : LIMITS.holdLoss) * 100;
}

/** Whether the game is drawn at `node` by repetition or by 50 moves without a capture or pawn move. */
function drawnByNow(node: Node): boolean {
  const place = (n: Node) => n.fen.split(" ").slice(0, 4).join(" ");
  let times = 0;
  for (let n: Node | null | undefined = node; n; n = n.parent) if (place(n) === place(node)) times++;
  return times >= 3 || Number(node.fen.split(" ")[4]) >= 100;
}

/** Why a move was taken back; `sentences` empty: nothing sure is known. */
export interface TakenBack {
  move: Node;
  coach: CoachId | null;
  sentences: Sentence[];
  notes: TermNote[];
}

/** The end of an exercise. */
export interface Result {
  reached: boolean;
  /** From White's view, as the review shows evaluations; null when the game is over. */
  score: Score | null;
  /** The game ended: with mate for you or for Stockfish, or drawn. */
  over: "win" | "loss" | "draw" | null;
  /** Why it is a draw. */
  draw: DrawReason | null;
  /** The moves that gave away the most, at most three, in the order played (not reached only). */
  costly: Node[];
}

interface Exercise {
  game: number;
  /** The mistake of the game. */
  mistake: Node;
  user: Side;
  goal: Goal;
  start: number;
  startScore: Score | null;
}

type Phase = "thinking" | "yours" | "back" | "done" | "error";

const flip = (s: Score, side: Side): Score => ({ kind: s.kind, value: side === "white" ? s.value : -s.value });

class PlayOnStore {
  exercise = $state.raw<Exercise | null>(null);
  phase = $state<Phase>("thinking");
  /** The moves played on, the better move first. */
  moves = $state.raw<Node[]>([]);
  /** A move of yours still being judged, or just taken back. */
  tried = $state.raw<Node | null>(null);
  back = $state.raw<TakenBack | null>(null);
  /** Moves taken back: at this move, and in all. */
  misses = $state(0);
  taken = $state(0);
  hintSquare = $state<string | null>(null);
  arrow = $state.raw<[string, string] | null>(null);
  result = $state.raw<Result | null>(null);
  error = $state<string | null>(null);
  /** The move shown once it is over. */
  at = $state(0);

  /** Counts the exercises and stops: an answer for an earlier one is dropped. */
  private run = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private look: Promise<string | null> | null = null;
  private losses = new Map<Node, number>();
  /** When the coach said each line; a line said is not said again while there are others. */
  private said: Record<string, number> = {};
  private clock = 1;

  get on(): boolean {
    return this.exercise !== null;
  }

  /** The goal, where the button is offered: at your Mistake, Miss or Blunder, while the better move
   *  itself is on the board (not further along its line), the position is not lost and the game not
   *  over, and Play is not open. */
  offered(): Goal | null {
    const line = review.line;
    if (this.on || app.screen === "play" || engine.missing || review.tab !== "review" || line?.kind !== "best" || review.lineIndex() !== 0) return null;
    const mr = review.moveReview(line.move);
    const user = review.detail?.game.user_color;
    if (!mr || !user || mr.color !== user || !["mistake", "miss", "blunder"].includes(mr.class)) return null;
    if (setupPosition(line.nodes[0].fen).isEnd() || drawnByNow(line.nodes[0])) return null;
    const score = review.lineScore();
    return goalOf(mr.ep_before, score && flip(score, user));
  }

  start(): boolean {
    const goal = this.offered();
    const line = review.line;
    const game = review.detail?.game;
    const mr = line && review.moveReview(line.move);
    if (!goal || !line || !game?.user_color || !mr) return false;
    this.exercise = { game: game.id, mistake: line.move, user: game.user_color, goal, start: mr.ep_before, startScore: review.lineScore() };
    // What the coach says in the review of this game is not said again first.
    this.said = Object.fromEntries(Object.values(review.voiced?.lines ?? {}).flat().map((id) => [id, 1]));
    this.begin(line.nodes[0]);
    return true;
  }

  /** The same exercise once more. */
  again(): void {
    if (this.phase === "done" || this.phase === "error") this.begin(this.moves[0]);
  }

  private begin(first: Node): void {
    this.reset();
    this.moves = [first];
    this.phase = "thinking";
    void this.ask(null);
  }

  private reset(): void {
    this.run++;
    clearTimeout(this.timer);
    this.look = null;
    this.losses.clear();
    this.moves = [];
    this.tried = this.back = this.result = null;
    this.arrow = null;
    this.hintSquare = this.error = null;
    this.misses = this.taken = this.at = 0;
  }

  /** Ends the exercise where it stands; the better move is on the board again. */
  stop(): void {
    if (!this.on) return;
    this.reset();
    this.exercise = null;
    void ipc.reviewPlayOnStop().catch(() => null);
  }

  /** Back to the move of the game the line was opened from. */
  toGame(): void {
    this.stop();
    review.backToGame();
  }

  /** Esc: back to the better move while it runs, back to the game at its end. */
  escape(): void {
    if (this.phase === "done" || this.phase === "error") this.toGame();
    else this.stop();
  }

  /** Your moves made since the start. */
  done(): number {
    return this.moves.length > 1 ? (this.moves.length - 1) >> 1 : 0; // the better move and the answers are not among them
  }

  /** The move you are at (1 to 8). */
  number(): number {
    return this.phase === "done" ? this.done() : Math.min(MOVES, this.done() + 1);
  }

  /** The position on the board. */
  node(): Node {
    if (this.phase === "done") return this.moves[this.at];
    return this.tried ?? this.moves[this.moves.length - 1];
  }

  dests(): Map<string, string[]> {
    if (this.phase !== "yours") return new Map();
    return chessgroundDests(setupPosition(this.node().fen), { chess960: review.chess960 }) as Map<string, string[]>;
  }

  /** Your move on the board. */
  play(orig: string, dest: string, promotion?: string): void {
    if (this.phase !== "yours") return;
    const node = moveFrom(this.node(), `${orig}${dest}`, review.chess960, promotion);
    if (!node) return;
    this.tried = node;
    this.back = null;
    this.hintSquare = null;
    this.arrow = null;
    this.phase = "thinking";
    sounds.play(soundFor(node.san ?? ""));
    void this.ask(node);
  }

  /** Marks the piece to move, never where it goes. */
  async hint(): Promise<void> {
    if (this.phase !== "yours" || this.hintSquare) return;
    const run = this.run;
    const at = this.moves.length;
    const best = await (this.look ??= this.search());
    if (!this.current(run) || this.phase !== "yours" || this.moves.length !== at) return;
    if (best) this.hintSquare = best.slice(0, 2);
    else this.look = null; // no answer: the next press asks again
  }

  // ---------- Stepping through it at the end ----------

  goTo(index: number): void {
    if (this.phase === "done") this.at = Math.max(0, Math.min(this.moves.length - 1, index));
  }

  // ---------- Stockfish ----------

  /** Whether an answer still belongs to the running exercise. Play open ends it. */
  private current(run: number): boolean {
    if (app.screen === "play") this.stop();
    return run === this.run && this.on;
  }

  private uci(): string[] {
    return this.moves.map((n) => n.uci!);
  }

  private search(): Promise<string | null> {
    const ex = this.exercise!;
    return ipc.reviewPlayOnLook(ex.game, ex.mistake.ply, this.uci()).catch(() => null);
  }

  private async ask(mine: Node | null): Promise<void> {
    const ex = this.exercise!;
    const run = this.run;
    const began = Date.now();
    try {
      const step = await ipc.reviewPlayOn(ex.game, ex.mistake.ply, this.uci(), mine?.uci ?? null, Math.floor(Math.random() * 1_000_000));
      if (!this.current(run)) return;
      if (!step) throw new Error("no answer");
      if (mine && step.judged?.taken_back) return this.takeBack(ex, mine, step);
      if (mine) {
        this.losses.set(mine, step.judged?.loss ?? 0);
        this.moves = [...this.moves, mine];
        this.tried = null;
        this.misses = 0;
      }
      if (mine && (this.done() >= MOVES || !step.reply)) {
        // An answer to the last move is not played any more, so it ends no game either.
        return this.finish(ex, step.reply ? { ...step, over: null } : step);
      }
      if (!step.reply) throw new Error("no reply");
      this.timer = setTimeout(() => this.answer(run, step), Math.max(0, REPLY_MS - (Date.now() - began)));
    } catch (e) {
      if (!this.current(run)) return;
      this.tried = null;
      this.error = String(e);
      this.phase = "error";
    }
  }

  private answer(run: number, step: ReviewPlayStep): void {
    if (!this.current(run)) return;
    const last = this.moves[this.moves.length - 1];
    const node = moveFrom(last, step.reply!, review.chess960);
    if (!node) {
      this.error = "illegal move";
      this.phase = "error";
      return;
    }
    this.moves = [...this.moves, node];
    if (step.over !== null) return this.finish(this.exercise!, step);
    sounds.play(soundFor(node.san ?? ""));
    this.phase = "yours";
    // Searched while you think: your move is then judged at once.
    this.look = this.search();
  }

  private takeBack(ex: Exercise, move: Node, step: ReviewPlayStep): void {
    const j = step.judged!;
    const voice = settings.value.review?.voice;
    const coach: CoachId | null = voice === "burl" || voice === "mila" ? voice : null;
    const before = move.parent!;
    const why = whyTakenBack(
      ex.game, ex.user, { ply: move.ply, class: j.class, color: ex.user, ep_after: j.ep }, j.facts,
      { user: ex.user, fen: before.fen, uci: move.uci, ply: move.ply, prev: before.san?.includes("x") ? before.uci : undefined, ideas: j.ideas, reply: j.line },
      coach, this.said,
    );
    this.misses++;
    this.taken++;
    for (const id of why?.lines ?? []) this.said[id] = ++this.clock;
    this.back = { move, coach, sentences: why?.sentences ?? [], notes: why?.notes ?? [] };
    this.phase = "back";
    sounds.play("wrong");
    const run = this.run;
    this.timer = setTimeout(() => {
      if (!this.current(run)) return;
      this.tried = null;
      this.arrow = this.misses >= ARROW_FROM && step.best ? [step.best.slice(0, 2), step.best.slice(2, 4)] : null;
      this.phase = "yours";
    }, BACK_MS);
  }

  private finish(ex: Exercise, step: ReviewPlayStep): void {
    const { over } = step;
    const draw = over?.draw ?? null;
    // A draw gives an advantage away; it is all one can ask for from a level or worse position.
    const ok = draw ? ex.goal !== "keep" : reached(ex.goal, ex.start, over?.points ?? step.ep ?? 0);
    const lost = (n: Node) => this.losses.get(n) ?? 0;
    this.result = {
      reached: ok,
      score: !over && step.score ? flip(step.score, ex.user) : null,
      over: !over ? null : draw ? "draw" : over.points === 1 ? "win" : "loss",
      draw,
      costly: ok || over ? [] : this.moves.filter((n) => lost(n) > COSTLY).sort((a, b) => lost(b) - lost(a)).slice(0, 3).sort((a, b) => a.ply - b.ply),
    };
    this.tried = this.back = null;
    this.arrow = null;
    this.hintSquare = null;
    this.at = this.moves.length - 1;
    this.phase = "done";
    sounds.play(ok ? "correct" : "end");
  }
}

export const playOn = new PlayOnStore();
