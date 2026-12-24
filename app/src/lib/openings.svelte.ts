// State of the Openings screen: the Library (a grid
// of the openings with our own text, by the first move, as White or Black; every other name of
// the Lichess chess-openings data through the search) and Train (the lines you learn). An opening
// shows its main line beside the board, to step through, with Learn this. Everything comes from
// the bundled data; nothing here reaches the network or the Play view (rule 1).

import { Chess } from "chessops/chess";
import { makeFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import { parseUci } from "chessops/util";
import { inApp, ipc, type LearnedLine, type LibrarySearch, type Opening, type OpeningCard, type OpeningLine, type Side } from "./ipc";
import { loadJson, save } from "./puzzles.svelte";

export type Tab = "library" | "train";

const SIDE_KEY = "luft.openings.side";
/** Pause after the last key before the search runs. */
const SEARCH_MS = 120;

/** The move at index `i` of a line from the start is played by `side`. */
export function isMine(i: number, side: Side): boolean {
  return (i % 2 === 0) === (side === "white");
}

/** "3.Bc4" for White's moves, "Nc6" for Black's, as in a line of moves. */
export function moveText(i: number, san: string): string {
  return i % 2 === 0 ? `${i / 2 + 1}.${san}` : san;
}

/** A name without the opening's: "Two Knights Defense" for "Italian Game: Two Knights Defense". */
export function shortName(opening: string, name: string): string {
  if (name === opening) return "";
  for (const sep of [": ", ", "]) if (name.startsWith(opening + sep)) return name.slice(opening.length + sep.length);
  return name;
}

/** The position after the first `ply` moves of a line (UCI from the start), and the last move. */
export function positionAt(uci: string[], ply: number): { fen: string; last?: [string, string]; turn: Side } {
  const pos = Chess.default();
  let last: [string, string] | undefined;
  for (const u of uci.slice(0, ply)) {
    const move = parseUci(u);
    if (!move || !pos.isLegal(move)) break;
    pos.play(move);
    last = [u.slice(0, 2), u.slice(2, 4)];
  }
  return { fen: makeFen(pos.toSetup()), last, turn: pos.turn };
}

/** The moves of a line from the start position, in SAN. */
export function sansOf(uci: string[]): string[] {
  const pos = Chess.default();
  return uci.map((u) => {
    const move = parseUci(u);
    if (!move) return u;
    const san = makeSan(pos, move);
    pos.play(move);
    return san;
  });
}

/** A move said by itself, always with its number: "3…Nf6", "4.d3" (`ply`: moves before it). */
export function numbered(ply: number, san: string): string {
  return `${Math.floor(ply / 2) + 1}${ply % 2 === 0 ? "." : "…"}${san}`;
}

/** The side to move after `plies` moves from the start. */
export function toMove(plies: number): Side {
  return plies % 2 === 0 ? "white" : "black";
}

/** A line as you learn it as `side`: it always ends with your move, so when the other side
 *  played the last move, your answer (checked with Stockfish) is appended. */
export function learnedMoves(line: OpeningLine, side: Side): { uci: string[]; san: string[]; answer: boolean } {
  if (line.answer && toMove(line.uci.length) === side) {
    return { uci: [...line.uci, line.answer.uci], san: [...line.san, line.answer.san], answer: true };
  }
  return { uci: line.uci, san: line.san, answer: false };
}

const sameMoves = (a: string[], b: string[]) => a.length === b.length && a.every((x, i) => x === b[i]);

/** The learned line with these moves, as this side. */
export function findLearned(list: LearnedLine[], side: Side, uci: string[]): LearnedLine | undefined {
  return list.find((l) => l.side === side && sameMoves(l.moves, uci));
}

/** Due: its repetition date has come (a new line is due at once). */
export function isDue(l: LearnedLine, now: number): boolean {
  return l.due_at !== null && l.due_at <= now;
}

/** Whole calendar days from `now` to `at` (0 = today or earlier). */
export function daysUntil(at: number, now: number): number {
  const day = (t: number) => {
    const d = new Date(t);
    return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000;
  };
  return Math.max(0, day(at) - day(now));
}

/** A Train row's two dates: when the line is due next and when it was last practiced. Calendar
 *  days, so a line practiced last night and due tonight reads "Due later today", not "Today". */
export type TrainNext = { key: "now" | "later" | "tomorrow" } | { key: "days"; n: number };
export type TrainLast = { key: "never" | "today" | "yesterday" } | { key: "days"; n: number };
export function trainDates(l: LearnedLine, now: number): { next: TrainNext; last: TrainLast } {
  let next: TrainNext;
  if (isDue(l, now) || l.due_at === null) next = { key: "now" };
  else {
    const d = daysUntil(l.due_at, now);
    next = d === 0 ? { key: "later" } : d === 1 ? { key: "tomorrow" } : { key: "days", n: d };
  }
  let last: TrainLast;
  if (l.last_at === null) last = { key: "never" };
  else {
    const d = daysUntil(now, l.last_at);
    last = d === 0 ? { key: "today" } : d === 1 ? { key: "yesterday" } : { key: "days", n: d };
  }
  return { next, last };
}

/** What a Train row adds to its opening's name when that opening has more than one line on the
 *  list: `mainLabel` for the main line, else the last part of the data's name ("Fried Liver
 *  Attack"); `null` for an opening's only line. */
export function rowVariation(l: LearnedLine, list: LearnedLine[], mainLabel: string): string | null {
  if (list.filter((x) => x.opening === l.opening && x.side === l.side).length < 2) return null;
  if (l.main) return mainLabel;
  const short = shortName(l.opening_name, l.name);
  return (short || l.name).split(", ").pop()!;
}

class OpeningsStore {
  tab = $state<Tab>("library");
  side = $state<Side>(loadJson<Side>(SIDE_KEY, "white", (v) => v === "white" || v === "black"));
  query = $state("");
  cards = $state<OpeningCard[] | null>(null);
  results = $state<LibrarySearch | null>(null);
  /** The opening beside the board, and the tab it was opened from. */
  opening = $state<Opening | null>(null);
  from = $state<Tab>("library");
  /** The variation shown; `null` is the main line. */
  variation = $state<OpeningLine | null>(null);
  /** The side you learn the line as: the side that chooses it, unless you switch. */
  learnSide = $state<Side>("white");
  ply = $state(0);
  flipped = $state(false);
  varsOpen = $state(false);
  learned = $state<LearnedLine[]>([]);
  error = $state<string | null>(null);
  busy = $state(false);

  #searchTimer: ReturnType<typeof setTimeout> | undefined;
  #searchSeq = 0;
  #openSeq = 0;

  /** The line on the board: the variation, or the main line. */
  line(): OpeningLine | null {
    return this.variation ?? this.opening?.main ?? null;
  }

  /** The line's moves as you learn it, with your answer where it needs one. */
  moves(): { uci: string[]; san: string[]; answer: boolean } {
    const line = this.line();
    return line ? learnedMoves(line, this.learnSide) : { uci: [], san: [], answer: false };
  }

  board() {
    return positionAt(this.moves().uci, this.ply);
  }

  orientation(): Side {
    const side = this.learnSide;
    return this.flipped ? (side === "white" ? "black" : "white") : side;
  }

  /** The shown line on your list as this side, if it is. */
  learnedNow(): LearnedLine | undefined {
    return this.opening && this.line() ? findLearned(this.learned, this.learnSide, this.moves().uci) : undefined;
  }

  /** Learn the shown line as the other side: the board turns, your answer follows. */
  setLearnSide(side: Side) {
    this.learnSide = side;
    this.flipped = false;
    this.ply = this.moves().uci.length;
  }

  dueCount(now = Date.now()): number {
    return this.learned.filter((l) => isDue(l, now)).length;
  }

  async load() {
    this.error = null;
    try {
      const [cards, learned] = await Promise.all([ipc.libraryCards(), ipc.learnedLines()]);
      this.cards = cards ?? [];
      this.learned = learned ?? [];
    } catch (e) {
      this.error = String(e);
    }
    if (this.query.trim()) void this.#search();
    this.#devStart();
  }

  /** Design checks in a plain browser (dev only): `?screen=openings` with `&tab=train`,
   *  `&q=gambit`, `&side=black`, `&open=italian`, `&open=italian&line=<uci,uci,…>`, `&as=black`
   *  (learn the line as that side). */
  #devStarted = false;
  #devStart() {
    if (inApp || !import.meta.env.DEV || this.#devStarted || typeof location === "undefined") return;
    this.#devStarted = true;
    const p = new URLSearchParams(location.search);
    const side = p.get("side");
    if (side === "white" || side === "black") this.side = side;
    if (p.get("tab") === "train") this.tab = "train";
    if (p.get("q")) {
      this.query = p.get("q")!;
      void this.#search();
    }
    const as = p.get("as");
    if (p.get("open")) void this.open(p.get("open")!, p.get("line")?.split(",") ?? null, as === "white" || as === "black" ? as : null);
  }

  setTab(tab: Tab) {
    this.#openSeq++;
    this.opening = null;
    this.variation = null;
    this.tab = tab;
  }

  setSide(side: Side) {
    this.side = side;
    save(SIDE_KEY, side);
    if (this.query.trim()) void this.#search();
  }

  setQuery(q: string) {
    this.query = q;
    clearTimeout(this.#searchTimer);
    if (!q.trim()) {
      this.#searchSeq++;
      this.results = null;
      return;
    }
    this.#searchTimer = setTimeout(() => void this.#search(), SEARCH_MS);
  }

  async #search() {
    const seq = ++this.#searchSeq;
    try {
      const r = await ipc.librarySearch(this.query, this.side);
      if (seq === this.#searchSeq) this.results = r ?? { openings: [], variations: [], more: 0 };
    } catch (e) {
      if (seq === this.#searchSeq) this.error = String(e);
    }
  }

  /** Opens an opening beside the board, at the end of its main line or of the line `uci` (as
   *  learned: with your answer), from `side`'s view (else the line's own side). */
  async open(id: string, uci: string[] | null = null, side: Side | null = null) {
    const seq = ++this.#openSeq;
    this.error = null;
    try {
      const o = await ipc.libraryOpening(id);
      if (seq !== this.#openSeq || !o) return;
      this.from = this.tab;
      this.opening = o;
      this.flipped = false;
      const lines = o.variations.flatMap((v) => v.lines);
      const matches = (l: OpeningLine) => !!uci && (sameMoves(l.uci, uci) || (!!l.answer && sameMoves([...l.uci, l.answer.uci], uci)));
      const found = uci && !matches(o.main) ? lines.find(matches) : null;
      this.variation = found ?? null;
      this.varsOpen = true; // the panel has the room
      this.learnSide = side ?? this.line()!.side;
      this.ply = this.moves().uci.length;
    } catch (e) {
      if (seq === this.#openSeq) this.error = String(e);
    }
  }

  close() {
    this.#openSeq++;
    this.opening = null;
    this.variation = null;
    this.tab = this.from;
  }

  /** Shows a variation, or the main line (`null`), at its end. */
  show(line: OpeningLine | null) {
    this.variation = line;
    this.learnSide = this.line()?.side ?? "white";
    this.flipped = false;
    this.ply = this.moves().uci.length;
    if (line) this.varsOpen = true;
  }

  goTo(ply: number) {
    const n = this.moves().uci.length;
    this.ply = Math.max(0, Math.min(n, ply));
  }

  async learn() {
    const o = this.opening;
    const line = this.line();
    if (!o || !line || this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      const added = await ipc.learnLine({ side: this.learnSide, moves: this.moves().uci, name: line.name, eco: line.eco, opening: o.id });
      if (added) this.learned = [...this.learned.filter((l) => l.id !== added.id), added].sort(byDue);
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  /** A line after a drill run: its new due date. */
  saved(line: LearnedLine) {
    this.learned = this.learned.map((l) => (l.id === line.id ? line : l)).sort(byDue);
  }

  async unlearn(id: number) {
    if (this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      await ipc.unlearnLine(id);
      this.learned = this.learned.filter((l) => l.id !== id);
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }
}

/** The earliest due first, as the backend sorts them. */
function byDue(a: LearnedLine, b: LearnedLine): number {
  return (a.due_at ?? Infinity) - (b.due_at ?? Infinity) || a.added_at - b.added_at || a.id - b.id;
}

export const openings = new OpeningsStore();
