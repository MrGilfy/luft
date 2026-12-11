// State of endgame practice, the second category on the Puzzles screen: the built-in
// drills with your progress, the endgame tables, and the drill being played. A drill is played
// on against perfect play from the tables; the backend judges each move and picks the reply,
// this side only shows it. A move that changes the result is taken back with an arrow for a
// move that keeps it; what the tables say is shown only then and at the end.

import { chessgroundDests } from "chessops/compat";
import { makeFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import { inApp, ipc, type DrillInfo, type DrillStart, type EndgameMoveReply, type EndgameScanStatus, type EndgameProgress, type EndgameReason, type EndgameReached, type EndgameTablesStatus, type EndgameTopic, type TbResult } from "./ipc";
import { legal, loadJson, save, setup, type Result } from "./puzzles.svelte";
import { soundFor, sounds } from "./sound";

export type Status = "idle" | "starting" | "playing" | "thinking" | "done";
export type MistakeKey = "win-draw" | "win-loss" | "draw-loss";

/** The topics in the order the screen shows them (the core's `TOPICS`); "yours" holds the
 *  positions from your games. */
export const TOPICS: EndgameTopic[] = ["mates", "pawns", "rooks", "queens", "yours"];

const TOPIC_KEY = "luft.endgames.topic";
/** Pause before the opponent's reply and between the moves of a shown solution. */
const REPLY_MS = 450;
/** How long a move that changed the result stays on the board. */
const WRONG_MS = 650;

/** Due: tried before and its repetition date has come. */
export function isDue(d: DrillInfo, now: number): boolean {
  return d.progress.attempts > 0 && d.progress.due_at !== null && d.progress.due_at <= now;
}

/** The next drill of a topic: due ones first, then new ones, then the one after `current` in
 *  the list (round again). */
export function pickNext(drills: DrillInfo[], topic: EndgameTopic, current: string | null, now: number): DrillInfo | null {
  const list = drills.filter((d) => d.topic === topic && d.ready);
  const others = list.filter((d) => d.id !== current);
  const due = others.find((d) => isDue(d, now));
  if (due) return due;
  const fresh = others.find((d) => d.progress.attempts === 0);
  if (fresh) return fresh;
  const at = list.findIndex((d) => d.id === current);
  return list[(at + 1) % Math.max(list.length, 1)] ?? null;
}

/** Which way a mistake changed the result, from the user's side. */
export function mistakeKey(before: TbResult, after: TbResult): MistakeKey {
  return before === "win" ? (after === "loss" ? "win-loss" : "win-draw") : "draw-loss";
}

/** The other side's only piece besides the king, with its square ("p" and "e3"), from a FEN;
 *  null when it has none or more than one. */
export function lastPiece(fen: string, user: "white" | "black"): { role: string; square: string } | null {
  const found: { role: string; square: string }[] = [];
  fen
    .split(" ")[0]
    .split("/")
    .forEach((row, i) => {
      let file = 0;
      for (const c of row) {
        if (/\d/.test(c)) file += Number(c);
        else {
          const theirs = user === "white" ? c === c.toLowerCase() : c === c.toUpperCase();
          if (theirs && c.toLowerCase() !== "k") found.push({ role: c.toLowerCase(), square: `${"abcdefgh"[file]}${8 - i}` });
          file += 1;
        }
      }
    });
  return found.length === 1 ? found[0] : null;
}

/** A finished attempt's result. Unlike Puzzles, any hint (the arrow too) counts as solved with
 *  help when the goal is reached: in a long drill one move shown is a small help.
 *  Missed only when the solution was shown, the limit ran out or the drill was left. */
export function attemptResult(reason: EndgameReason, helped: number, mistakes: number): Result {
  const reached: EndgameReason[] = ["mate", "promoted", "captured", "dead_draw", "held"];
  if (!reached.includes(reason)) return "failed";
  return helped > 0 ? "hint" : mistakes > 0 ? "mistake" : "solved";
}

/** The topic's counts for the panel head. */
export function topicCounts(drills: DrillInfo[], topic: EndgameTopic, now: number): { n: number; solved: number; due: number } {
  const list = drills.filter((d) => d.topic === topic);
  return { n: list.length, solved: list.filter((d) => d.progress.solved > 0).length, due: list.filter((d) => isDue(d, now)).length };
}

/** Design checks in a plain browser may open a topic directly: `?cat=endgames&topic=rooks`. */
function devTopic(): EndgameTopic | null {
  if (inApp || !import.meta.env.DEV || typeof location === "undefined") return null;
  const t = new URLSearchParams(location.search).get("topic") as EndgameTopic | null;
  return t && TOPICS.includes(t) ? t : null;
}

class EndgameStore {
  tables = $state<EndgameTablesStatus | null>(null);
  /** The scan of your games for your positions. */
  scan = $state<EndgameScanStatus | null>(null);
  drills = $state.raw<DrillInfo[]>([]);
  loaded = $state(false);
  error = $state<string | null>(null);
  topic = $state<EndgameTopic>(devTopic() ?? loadJson(TOPIC_KEY, "mates" as EndgameTopic, (v) => TOPICS.includes(v as EndgameTopic)));

  current = $state.raw<DrillInfo | null>(null);
  start = $state.raw<DrillStart | null>(null);
  status = $state<Status>("idle");
  /** The position on the board, and the moves from the drill's start (UCI, both sides). */
  fen = $state("8/8/8/8/8/8/8/8 w - - 0 1");
  moves = $state.raw<string[]>([]);
  userMoves = $state(0);
  /** A move that changed the result, shown for a moment before it is taken back. */
  wrongFen = $state<string | null>(null);
  wrongMove = $state<string | null>(null);
  /** The last mistake: what it did, in SAN, and a move that keeps the result. */
  mistake = $state<{ key: MistakeKey; san: string; better: string | null } | null>(null);
  mistakes = $state(0);
  /** For the move asked for now: 0 none, 1 the piece marked, 2 the move as an arrow. */
  hint = $state(0);
  hintUci = $state<string | null>(null);
  helped = $state(0);
  result = $state<Result | null>(null);
  reason = $state<EndgameReason | null>(null);
  /** The attempt's progress as stored, and the best before it. */
  progress = $state<EndgameProgress | null>(null);
  bestBefore = $state<number | null>(null);
  moveError = $state<string | null>(null);

  /** The tables the built-in drills need are all there. */
  packReady = $derived(!!this.tables && this.tables.pack.files > 0 && this.tables.pack.present === this.tables.pack.files);
  /** Topics that have drills, in order; your positions always, with how the scan went. */
  topics = $derived(TOPICS.filter((t) => t === "yours" || this.drills.some((d) => d.topic === t)));
  list = $derived(this.drills.filter((d) => d.topic === this.topic));
  finished = $derived(this.status === "done");

  private seed = 0;
  private startedAt = 0;
  /** Changes with every drill started, so a late answer for an old one is dropped. */
  private token = 0;
  private timers: ReturnType<typeof setTimeout>[] = [];

  async loadTables() {
    try {
      this.tables = await ipc.endgameTablesStatus();
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Follows the tables' status; once a download is done, the drills learn their tables are here. */
  watchTables(): () => void {
    const off = ipc.onEndgameTablesStatus((s) => {
      const wasBusy = this.tables?.phase === "downloading" || this.tables?.phase === "paused";
      this.tables = s;
      // New tables may cover more of your games: scan again, then list.
      if (wasBusy && (s.phase === "idle" || s.phase === "failed")) void this.loadDrills().then(() => this.startScan());
    });
    return () => void off.then((f) => f());
  }

  async load() {
    await this.loadTables();
    await this.loadDrills();
    await this.startScan();
  }

  /** Scans your games for your positions; the backend skips it when nothing changed. */
  async startScan() {
    try {
      this.scan = await ipc.endgameScanStatus();
      await ipc.endgameScan();
    } catch (e) {
      this.error = String(e);
    }
  }

  /** Follows the scan; when it ends, the list gets the positions it found. */
  watchScan(): () => void {
    const off = ipc.onEndgameScanStatus((s) => {
      const wasBusy = this.scan?.phase === "scanning" || this.scan?.phase === "paused";
      this.scan = s;
      if (wasBusy && (s.phase === "idle" || s.phase === "failed")) void this.loadDrills();
    });
    return () => void off.then((f) => f());
  }

  async loadDrills() {
    try {
      this.drills = (await ipc.endgameDrills()) ?? [];
      this.error = null;
    } catch (e) {
      this.error = String(e);
    }
    this.loaded = true;
    if (!this.topics.includes(this.topic) && this.topics.length) this.topic = this.topics[0];
    // Keep the drill on the board in step (its progress), or start one.
    const cur = this.current && this.drills.find((d) => d.id === this.current!.id);
    if (cur) this.current = cur;
    else if (this.status === "idle" && this.packReady) void this.next();
  }

  /** From Insights: the positions from your games. A screen not loaded yet starts there. */
  openYours() {
    if (this.topic === "yours") return;
    this.topic = "yours";
    save(TOPIC_KEY, "yours");
    if (this.loaded) void this.next();
  }

  setTopic(topic: EndgameTopic) {
    if (topic === this.topic) return;
    this.topic = topic;
    save(TOPIC_KEY, topic);
    void this.next();
  }

  /** The next drill of the topic; an unfinished one with moves played counts as ended. */
  async next() {
    this.leave();
    const d = pickNext(this.drills, this.topic, this.current?.id ?? null, Date.now());
    if (d) await this.begin(d);
    else this.reset(null);
  }

  /** A drill from the list (the current one starts again). */
  async open(id: string) {
    const d = this.drills.find((x) => x.id === id);
    if (!d) return;
    this.leave();
    await this.begin(d);
  }

  /** Leaving a drill midway: with moves played it counts as missed ("ended"). */
  leave() {
    if (this.current && !this.finished && this.userMoves > 0) this.record("ended");
  }

  private reset(d: DrillInfo | null) {
    this.clearTimers();
    this.token++;
    this.current = d;
    this.start = null;
    this.status = d ? "starting" : "idle";
    // A random drill's position comes with the start.
    this.fen = d && !d.random ? d.fen : "8/8/8/8/8/8/8/8 w - - 0 1";
    this.moves = [];
    this.userMoves = 0;
    this.wrongFen = null;
    this.wrongMove = null;
    this.mistake = null;
    this.mistakes = 0;
    this.hint = 0;
    this.hintUci = null;
    this.helped = 0;
    this.result = null;
    this.reason = null;
    this.progress = null;
    this.bestBefore = d?.progress.best_moves ?? null;
    this.moveError = null;
  }

  private async begin(d: DrillInfo) {
    this.reset(d);
    const token = this.token;
    try {
      const start = await ipc.endgameStart(d.id);
      if (token !== this.token) return;
      this.start = start;
      if (start) this.fen = start.fen;
      this.seed = Math.floor(Math.random() * 2 ** 32);
      this.startedAt = Date.now();
      this.status = "playing";
    } catch (e) {
      if (token !== this.token) return;
      this.moveError = String(e);
      this.status = "idle";
    }
  }

  /** The side the user plays: the side to move at the start. */
  user(): "white" | "black" {
    return this.start?.user ?? this.current?.user ?? "white";
  }

  /** The board as shown: with a wrong move for a moment. */
  boardFen(): string {
    return this.wrongFen ?? this.fen;
  }

  turn(): "white" | "black" {
    return setup(this.boardFen()).turn;
  }

  inCheck(): boolean {
    return setup(this.boardFen()).isCheck();
  }

  lastMove(): [string, string] | undefined {
    const uci = this.wrongMove ?? this.moves.at(-1);
    return uci ? [uci.slice(0, 2), uci.slice(2, 4)] : undefined;
  }

  dests(): Map<string, string[]> {
    if (this.status !== "playing" || this.wrongFen) return new Map();
    const pos = setup(this.fen);
    return pos.turn === this.user() ? chessgroundDests(pos) : new Map();
  }

  /** The limit for mate and win goals, the hold length for a draw. */
  target(): number | null {
    const s = this.start;
    if (!s) return null;
    return s.goal === "draw" ? s.hold : s.limit;
  }

  /** Hint 1: the piece the tables would move; hint 2: the move as an arrow. */
  async hintNext() {
    if (this.status !== "playing" || this.hint >= 2) return;
    const token = this.token;
    if (!this.hintUci) {
      const fen = this.fen;
      const uci = await ipc.endgameHint(fen).catch(() => null);
      if (token !== this.token || fen !== this.fen || !uci) return;
      this.hintUci = uci;
    }
    this.hint++;
    this.helped = Math.max(this.helped, this.hint);
  }

  hintSquare(): string | null {
    return this.hint >= 1 && this.hintUci && !this.finished ? this.hintUci.slice(0, 2) : null;
  }

  /** With hint 2, the promotion piece of the tables' move. */
  hintPromotion(): string | null {
    return this.hint >= 2 && this.hintUci && this.hintUci.length > 4 && !this.finished ? this.hintUci[4] : null;
  }

  hintMove(): [string, string] | null {
    return this.hint >= 2 && this.hintUci && !this.finished ? [this.hintUci.slice(0, 2), this.hintUci.slice(2, 4)] : null;
  }

  /** A move on the board: shown at once, judged by the tables, then the reply. */
  async play(orig: string, dest: string, promotion?: string) {
    const d = this.current;
    const s = this.start;
    if (!d || !s || this.status !== "playing") return;
    const before = this.fen;
    const pos = setup(before);
    const local = legal(pos, `${orig}${dest}${promotion ?? ""}`) ?? legal(pos, `${orig}${dest}q`);
    if (!local) return;
    const token = this.token;
    this.status = "thinking";
    this.moveError = null;
    this.mistake = null;
    // Shown at once, as the board already moved it, with the piece picked for a promotion.
    const shown = pos.clone();
    shown.play(local);
    this.wrongFen = makeFen(shown.toSetup());
    this.wrongMove = `${orig}${dest}`;
    let reply: EndgameMoveReply | null;
    try {
      reply = await ipc.endgameMove(before, orig, dest, promotion ?? null, s.goal, this.userMoves + 1, this.seed + this.moves.length);
    } catch (e) {
      if (token !== this.token) return;
      this.moveError = String(e);
      this.wrongFen = null;
      this.wrongMove = null;
      this.status = "playing";
      return;
    }
    if (token !== this.token) return;
    if (!reply) {
      this.wrongFen = null;
      this.wrongMove = null;
      this.status = "playing";
      return;
    }
    if (reply.mistake) {
      // Taken back after a moment; an arrow shows a move that keeps the result.
      this.mistakes++;
      this.wrongFen = reply.fen;
      this.wrongMove = reply.played.uci;
      this.mistake = { key: mistakeKey(reply.mistake.before, reply.mistake.after), san: reply.played.san, better: reply.mistake.better };
      sounds.play(soundFor(reply.played.san, false));
      sounds.play("wrong");
      this.later(() => {
        this.wrongFen = null;
        this.wrongMove = null;
        this.hint = 0;
        this.hintUci = null;
        this.status = "playing";
      }, WRONG_MS);
      return;
    }
    // The move stands.
    const move = legal(pos, reply.played.uci);
    if (move) pos.play(move);
    this.fen = makeFen(pos.toSetup());
    this.wrongFen = null;
    this.wrongMove = null;
    this.moves = [...this.moves, reply.played.uci];
    this.userMoves++;
    this.hint = 0;
    this.hintUci = null;
    const last = !reply.reply;
    sounds.play(soundFor(reply.played.san, last));
    if (!reply.reply) {
      this.finish(reply.reached ?? "ended");
      return;
    }
    const answer = reply.reply;
    this.later(() => {
      this.fen = reply.fen;
      this.moves = [...this.moves, answer.uci];
      sounds.step(soundFor(answer.san, !!reply.reached));
      if (reply.reached) this.finish(reply.reached);
      else if (s.limit !== null && this.userMoves >= s.limit) this.finish("too_slow");
      else this.status = "playing";
    }, REPLY_MS);
  }

  private finish(reason: EndgameReached | "too_slow" | "ended") {
    this.status = "done";
    this.record(reason);
    if (this.result !== "failed") sounds.play("correct");
  }

  /** Plays the tables' line on from here; the drill counts as missed. */
  async showSolution() {
    const s = this.start;
    if (!this.current || !s || this.status !== "playing") return;
    const token = this.token;
    this.status = "done";
    this.mistake = null;
    this.record("shown");
    const line = (await ipc.endgameSolution(this.fen, s.goal).catch(() => null)) ?? [];
    line.forEach((uci, i) => {
      this.later(() => {
        if (token !== this.token) return;
        const pos = setup(this.fen);
        const move = legal(pos, uci);
        if (!move) return;
        const san = makeSan(pos, move);
        pos.play(move);
        this.fen = makeFen(pos.toSetup());
        this.moves = [...this.moves, uci];
        sounds.step(soundFor(san, i === line.length - 1));
      }, REPLY_MS * (i + 1));
    });
  }

  private record(reason: EndgameReason) {
    const d = this.current;
    if (!d) return;
    const result = attemptResult(reason, this.helped, this.mistakes);
    this.result = result;
    this.reason = reason;
    const token = this.token;
    const seconds = Math.round((Date.now() - this.startedAt) / 1000);
    void ipc
      .endgameFinish({ drill: d.id, result, reason, moves: this.userMoves, optimum: this.start?.optimum ?? null, seconds })
      .then((progress) => {
        if (!progress) return;
        this.drills = this.drills.map((x) => (x.id === d.id ? { ...x, progress } : x));
        if (token === this.token) {
          this.progress = progress;
          this.current = this.drills.find((x) => x.id === d.id) ?? this.current;
        }
      })
      .catch((e) => {
        if (token === this.token) this.moveError = String(e);
      });
  }

  private later(f: () => void, ms: number) {
    this.timers.push(setTimeout(f, ms));
  }

  private clearTimers() {
    for (const t of this.timers) clearTimeout(t);
    this.timers = [];
  }
}

export const endgames = new EndgameStore();
