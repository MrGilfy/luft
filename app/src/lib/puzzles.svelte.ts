// State of the Puzzles screen: puzzles from your games and from the
// Lichess database on one screen with one repetition, with filters, the one being solved and
// how it goes, and this session's results. Runs: "Against the clock" and "Three lives",
// unrated, from the Lichess catalogue along a fixed ramp; a wrong move loses the puzzle and a
// life, checked as on Lichess (the solution's move or any mate, no engine). Chess rules come from chessops; a
// move that differs from the solution is checked by the backend (an equally good move counts),
// and every mate counts where a mate is due.

import { Chess, normalizeMove, type Position } from "chessops/chess";
import { chessgroundDests } from "chessops/compat";
import { makeFen, parseFen } from "chessops/fen";
import { makeSan } from "chessops/san";
import type { Move } from "chessops/types";
import { makeSquare, parseUci } from "chessops/util";
import { inApp, ipc, type Fact, type PieceAt, type PuzzleItem, type RatingView, type RunItem, type RunMode, type RunSaved, type RunSummary, type WeakTheme } from "./ipc";
import { settings } from "./settings.svelte";
import { soundFor, sounds } from "./sound";

export type Source = "game" | "lichess";
export type Status = "solving" | "checking" | "wrong" | "solved" | "failed";
/** How a puzzle went: solved cleanly, solved after a wrong move (no hint),
 *  solved with the piece marked, or missed (the move shown as an arrow, or the solution). */
export type Result = "solved" | "mistake" | "hint" | "failed";
export type Kind = PuzzleItem["kind"];
export type Color = "white" | "black";
export type Phase = NonNullable<PuzzleItem["phase"]>;

export interface Filters {
  kinds: Kind[];
  colors: Color[];
  phases: Phase[];
  /** One theme id, or "" for all. */
  theme: string;
}

/** Easier / Normal / Harder: −300 / 0 / +300 around your rating. */
export type Difficulty = -1 | 0 | 1;

/** Practice (your set, rated, repeated), a run, or a theme set. */
export type Mode = "practice" | RunMode | "theme";
export const MODES: Mode[] = ["practice", "clock3", "clock5", "lives", "theme"];

/** What a mode shows before it starts: its rules, your best and your last runs or sets. */
export interface RunRules {
  /** The clock in seconds (runs against the clock). */
  seconds: number | null;
  /** Lives (runs); 0 for a theme set. */
  lives: number;
  /** Puzzles in a theme set; 0 for runs. */
  size: number;
  best: number | null;
  /** Newest first. */
  recent: RunSummary[];
  /** The puzzles it needs are there. */
  ready: boolean;
}

/** A run or a theme set: before its first puzzle, going on, or over. A run (Against the
 *  clock, Three lives) is unrated and checked on the screen; a theme set is played as
 *  practice (rated, hints, your own puzzles repeat). After either, any of its puzzles can be
 *  played again, unrated (`replay`). */
export interface Run {
  mode: RunMode | "theme";
  /** The theme of a set. */
  theme: string | null;
  phase: "ready" | "starting" | "running" | "over";
  info: RunRules | null;
  /** Wall clock at the start (stored) and the monotonic clock for the countdown. */
  startedAt: number;
  clockFrom: number;
  /** Fetched puzzles not shown yet, and the ramp index of the next one to fetch. */
  queue: PuzzleItem[];
  fetchFrom: number;
  /** Each puzzle shown, with how it went. */
  items: (RunItem & { puzzle: PuzzleItem })[];
  score: number;
  mistakes: number;
  saved: RunSaved | null;
  error: string | null;
  /** The puzzle of `items` being played again after the end. */
  replay: number | null;
}

const EMPTY: Filters = { kinds: [], colors: [], phases: [], theme: "" };
const STORAGE_KEY = "luft.puzzles.filters";
const SOURCES_KEY = "luft.puzzles.sources";
const DIFFICULTY_KEY = "luft.puzzles.difficulty";
const MODE_KEY = "luft.puzzles.mode";
const SET_THEME_KEY = "luft.puzzles.setTheme";
const CATEGORY_KEY = "luft.puzzles.category";
const LAST_RUN_KEY = "luft.puzzles.lastRun";
const SETTINGS_OPEN_KEY = "luft.puzzles.settingsOpen";
const RUN_MODES: RunMode[] = ["clock3", "clock5", "lives"];

/** The switch at the top of the Puzzles panel: puzzles, or endgame drills. */
export type Category = "puzzles" | "endgames";

/** Design checks in a plain browser may open a category directly: `?screen=puzzles&cat=endgames`. */
function devCategory(): Category | null {
  if (inApp || !import.meta.env.DEV || typeof location === "undefined") return null;
  const cat = new URLSearchParams(location.search).get("cat");
  return cat === "puzzles" || cat === "endgames" ? cat : null;
}
/** Puzzles in a theme set, until the backend says (`luft_core::puzzle::runs::SET_SIZE`). */
const SET_SIZE = 10;
/** In a run: the opponent's reply comes faster, and more puzzles are fetched below this many. */
const RUN_REPLY_MS = 150;
const RUN_REFILL = 4;
/** In a run, the pause after a solved puzzle before the next. */
const RUN_NEXT_MS = 300;
/** Pause before the opponent's reply and between the moves of a shown solution. */
const REPLY_MS = 450;
/** How long a wrong move stays on the board. */
const WRONG_MS = 650;
/** How many of your weak motifs the filter suggests. */
const WEAK_SHOWN = 3;
/** Themes that only say how long the solution is: not offered as a filter or hint. */
export const LENGTH_THEMES = ["oneMove", "short", "long", "veryLong"];

/** The groups of the theme filter, in order (checkpoint 3). A theme in none of them goes to
 *  "other", so a theme Lichess adds later still shows. */
export const THEME_GROUPS = {
  motifs: [
    "hangingPiece", "fork", "pin", "skewer", "discoveredAttack", "discoveredCheck", "doubleCheck", "xRayAttack", "deflection", "attraction",
    "capturingDefender", "interference", "clearance", "intermezzo", "trappedPiece", "sacrifice", "quietMove", "collinearMove", "threat", "pinBreaks",
  ],
  attack: ["exposedKing", "kingsideAttack", "queensideAttack", "attackingF2F7", "defensiveMove", "zugzwang"],
  pawns: ["advancedPawn", "promotion", "underPromotion", "enPassant", "castling"],
  mates: [
    "mate", "backRankMate", "smotheredMate", "anastasiaMate", "arabianMate", "balestraMate", "blindSwineMate", "bodenMate", "cornerMate", "doubleBishopMate",
    "dovetailMate", "epauletteMate", "hookMate", "killBoxMate", "morphysMate", "operaMate", "pillsburysMate", "swallowstailMate", "triangleMate", "vukovicMate",
  ],
  endgames: ["pawnEndgame", "knightEndgame", "bishopEndgame", "rookEndgame", "queenEndgame", "queenRookEndgame"],
  goals: ["equality", "advantage", "crushing"],
  origin: ["master", "masterVsMaster", "superGM"],
} as const;
export type ThemeGroup = keyof typeof THEME_GROUPS | "other";

/** Themes not offered in the filter: the length, the mate's length, and the phase (its own filter). */
export function filterable(theme: string): boolean {
  return !LENGTH_THEMES.includes(theme) && !theme.startsWith("mateIn") && !["opening", "middlegame", "endgame"].includes(theme);
}

/** The themes in their groups, each group sorted by the name shown; empty groups left out. */
export function groupThemes(themes: string[], name: (theme: string) => string): { group: ThemeGroup; themes: string[] }[] {
  const of = (t: string): ThemeGroup => (Object.keys(THEME_GROUPS) as (keyof typeof THEME_GROUPS)[]).find((g) => (THEME_GROUPS[g] as readonly string[]).includes(t)) ?? "other";
  const order: ThemeGroup[] = [...(Object.keys(THEME_GROUPS) as ThemeGroup[]), "other"];
  return order
    .map((group) => ({ group, themes: themes.filter((t) => of(t) === group).sort((a, b) => name(a).localeCompare(name(b))) }))
    .filter((g) => g.themes.length > 0);
}

/** The name of a theme: ours, or for a theme we do not know yet the id in words. */
export function themeName(theme: string, names: Record<string, string>): string {
  return names[theme] ?? theme.replace(/([A-Z0-9]+)/g, " $1").toLowerCase();
}

function loadFilters(): Filters {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) return { ...EMPTY, ...JSON.parse(raw) };
  } catch {
    // Storage unavailable: no filters.
  }
  return structuredClone(EMPTY);
}

export function loadJson<T>(key: string, fallback: T, valid: (v: unknown) => boolean): T {
  try {
    const raw = localStorage.getItem(key);
    const value = raw ? JSON.parse(raw) : null;
    if (valid(value)) return value as T;
  } catch {
    // Storage unavailable.
  }
  return fallback;
}

export function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Not kept for the next start.
  }
}

export function setup(fen: string): Position {
  return Chess.fromSetup(parseFen(fen).unwrap()).unwrap();
}

export function legal(pos: Position, uci: string): Move | undefined {
  const parsed = parseUci(uci);
  if (!parsed) return undefined;
  const move = normalizeMove(pos, parsed);
  return pos.isLegal(move) ? move : undefined;
}

/** The side to move in a FEN. */
export function sideOf(fen: string): Color {
  return fen.split(" ")[1] === "b" ? "black" : "white";
}

/** The full move number and side of the solver's first move, from the FEN. */
export function moveLabelAt(fen: string): { number: number; black: boolean } {
  const parts = fen.split(" ");
  return { number: Number(parts[5] ?? 1), black: parts[1] === "b" };
}

/** SAN of a line from `fen`, with move numbers ("23. Qxe6 Qd7 24. Qb3"). */
export function sanLine(fen: string, moves: string[]): string {
  const pos = setup(fen);
  let { number, black } = moveLabelAt(fen);
  const out: string[] = [];
  moves.forEach((uci, i) => {
    const move = legal(pos, uci);
    if (!move) return;
    if (!black) out.push(`${number}.`);
    else if (i === 0) out.push(`${number}…`);
    out.push(makeSan(pos, move));
    pos.play(move);
    if (black) number++;
    black = !black;
  });
  return out.join(" ");
}

/** Whether a puzzle passes the filters. */
export function matches(p: PuzzleItem, f: Filters): boolean {
  if (f.kinds.length && !f.kinds.includes(p.kind)) return false;
  if (f.colors.length && !f.colors.includes(sideOf(p.fen))) return false;
  if (f.phases.length && (!p.phase || !f.phases.includes(p.phase))) return false;
  if (f.theme && !p.themes.includes(f.theme)) return false;
  return true;
}

/** Tried and never offered again: every Lichess puzzle once you tried it, and
 *  your own puzzles when "Repeat my own puzzles" is off. */
export function isGone(p: PuzzleItem, repeatOwn: boolean): boolean {
  return p.retired || (p.attempts > 0 && (p.source === "lichess" || !repeatOwn));
}

/** Tried before and due again (a puzzle tried before the repetition kept a schedule is due).
 *  Only your own puzzles repeat. */
export function isDue(p: PuzzleItem, now: number, repeatOwn = true): boolean {
  return p.attempts > 0 && !isGone(p, repeatOwn) && (p.due_at === null || p.due_at <= now);
}

/** The order puzzles come in: due ones first (longest due first), then new ones from your games
 *  (newest game first), then Lichess puzzles shown but not tried yet, then those not due yet
 *  (soonest first; only when practicing); tried ones that do not repeat last (never offered).
 *  New Lichess puzzles are picked from the catalogue when the list has nothing left. */
export function ordered(list: PuzzleItem[], now: number, repeatOwn = true): PuzzleItem[] {
  const rank = (p: PuzzleItem) => (isDue(p, now, repeatOwn) ? 0 : isGone(p, repeatOwn) ? 4 : p.attempts === 0 ? (p.source === "game" ? 1 : 2) : 3);
  const due = (p: PuzzleItem) => (rank(p) === 0 || rank(p) === 3 ? (p.due_at ?? 0) : 0);
  return list.map((p, i) => ({ p, i })).sort((a, b) => rank(a.p) - rank(b.p) || due(a.p) - due(b.p) || a.i - b.i).map((x) => x.p);
}

/** The material a solution itself wins: the pieces the solver takes and those taken back, the
 *  same kinds cancelled ("the bishop on e3", "a rook for a knight"). Empty when it wins nothing. */
export function solutionTrade(fen: string, solution: string[]): { won: PieceAt[]; gave: PieceAt[] } {
  const pos = setup(fen);
  const solver = pos.turn;
  const won: PieceAt[] = [];
  const gave: PieceAt[] = [];
  for (const uci of solution) {
    const move = legal(pos, uci);
    if (!move || !("from" in move)) break;
    let square = move.to;
    let taken = pos.board.get(square);
    // En passant: the pawn taken is beside the square moved to.
    if (!taken && pos.board.get(move.from)?.role === "pawn" && (move.from & 7) !== (move.to & 7)) {
      square = (move.from & ~7) | (move.to & 7);
      taken = pos.board.get(square);
    }
    if (taken && taken.color !== pos.turn) {
      (pos.turn === solver ? won : gave).push({ piece: taken.role, square: makeSquare(square), color: taken.color });
    }
    pos.play(move);
  }
  for (const g of [...gave]) {
    const i = won.findIndex((w) => w.piece === g.piece);
    if (i >= 0) {
      won.splice(i, 1);
      gave.splice(gave.indexOf(g), 1);
    }
  }
  return { won, gave };
}

const WORTH: Record<string, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 0 };

/** The reason shown after a puzzle: material is named by what the solution takes, not by the
 *  engine's line beyond it ("5… Bxe3 wins the bishop", not "9 pawns' worth"). */
export function puzzleReason(p: PuzzleItem): Fact | null {
  const reason = p.reason;
  if (!reason || reason.kind !== "winsMaterial") return reason;
  const trade = solutionTrade(p.fen, p.solution);
  const amount = trade.won.reduce((n, x) => n + WORTH[x.piece], 0) - trade.gave.reduce((n, x) => n + WORTH[x.piece], 0);
  // The gain comes only after the solution: the line's own account stays.
  if (amount <= 0) return reason;
  const piece = trade.won.find((w) => w.square === reason.piece.square) ?? [...trade.won].sort((a, b) => WORTH[b.piece] - WORTH[a.piece])[0];
  return { ...reason, amount, trade, piece };
}

/** The result of a finished attempt: an arrow or the solution is a miss, the piece marked is
 *  help, a wrong move without a hint is a mistake. */
export function resultOf(helped: number, mistakes: number): Result {
  return helped >= 2 ? "failed" : helped >= 1 ? "hint" : mistakes > 0 ? "mistake" : "solved";
}

class PuzzleStore {
  /** Which sources are on; both by default. */
  sources = $state<Source[]>(loadJson(SOURCES_KEY, ["game", "lichess"], (v) => Array.isArray(v) && v.length > 0));
  difficulty = $state<Difficulty>(loadJson(DIFFICULTY_KEY, 0, (v) => v === -1 || v === 0 || v === 1));
  /** The Lichess catalogue is downloaded. */
  lichessReady = $state(false);
  lichessThemes = $state.raw<string[]>([]);
  /** The themes behind the mistakes of your games, most frequent first. */
  weak = $state.raw<WeakTheme[]>([]);
  /** Your puzzle rating (Lichess puzzles only). */
  rating = $state<RatingView | null>(null);
  /** The rating change of the puzzle just finished. */
  ratingChange = $state<number | null>(null);
  /** No Lichess puzzle in the catalogue passes the filters. */
  lichessNone = $state(false);
  /** Picking a Lichess puzzle. */
  fetching = $state(false);
  all = $state.raw<PuzzleItem[]>([]);
  loading = $state(false);
  loaded = $state(false);
  error = $state<string | null>(null);
  filters = $state<Filters>(loadFilters());

  current = $state.raw<PuzzleItem | null>(null);
  /** Moves played from the puzzle position (UCI): the solver's and the replies. */
  played = $state.raw<string[]>([]);
  status = $state<Status>("solving");
  /** A wrong move shown for a moment before the board goes back. */
  wrongMove = $state<string | null>(null);
  mistakes = $state(0);
  /** For the move asked for now: 0 none, 1 the piece marked, 2 the move as an arrow. */
  hint = $state(0);
  /** The most help this puzzle got: 1 counts as solved with help, 2 as missed. */
  helped = $state(0);
  /** How the puzzle went, once finished. */
  result = $state<Result | null>(null);
  /** Going through puzzles that are not due yet (after the due and new ones are done). */
  practice = $state(false);
  /** Where the puzzle stands after this attempt (from the store). */
  dueAt = $state<number | null>(null);
  /** Another move was accepted: the solution move in SAN, to say it is stronger. */
  stronger = $state<string | null>(null);
  /** The solver mated with a move other than the solution's. */
  otherMate = $state(false);
  checkError = $state<string | null>(null);
  /** This session's results, in order. */
  session = $state.raw<{ id: number; result: Result }[]>([]);

  /** Puzzles or endgame drills, remembered. */
  category = $state<Category>(devCategory() ?? loadJson(CATEGORY_KEY, "puzzles" as Category, (v) => v === "puzzles" || v === "endgames"));
  /** Practice or a run, remembered. */
  mode = $state<Mode>(loadJson(MODE_KEY, "practice" as Mode, (v) => MODES.includes(v as Mode)));
  /** The run last chosen: "Run" in the settings starts there. */
  lastRun = $state<RunMode>(loadJson(LAST_RUN_KEY, "clock3" as RunMode, (v) => RUN_MODES.includes(v as RunMode)));
  /** The settings are unfolded (in place of the task); remembered. */
  settingsOpen = $state<boolean>(
    // Design checks in a plain browser: `&settings` opens them.
    (!inApp && import.meta.env.DEV && typeof location !== "undefined" && new URLSearchParams(location.search).has("settings")) ||
      loadJson(SETTINGS_OPEN_KEY, false, (v) => typeof v === "boolean"),
  );
  run = $state<Run | null>(null);
  /** The theme of the next theme set, remembered. */
  setTheme = $state<string>(loadJson(SET_THEME_KEY, "fork", (v) => typeof v === "string" && v.length > 0));
  /** "Train …" from Insights: start a set as soon as the puzzles are loaded. */
  private pendingSet = false;
  /** The monotonic clock, ticking while a clock run is on. */
  now = $state(0);
  private ticker: ReturnType<typeof setInterval> | null = null;
  private refilling: Promise<void> | null = null;

  private startedAt = 0;
  private skipped = new Set<number>();
  private timers: ReturnType<typeof setTimeout>[] = [];

  /** Your own puzzles repeat (setting, on by default); Lichess puzzles never do. */
  repeatOwn = $derived(settings.value.puzzles?.repeat_own ?? true);
  /** The puzzles that pass the filters, in the order they come. */
  list = $derived(ordered(this.all.filter((p) => this.sources.includes(p.source) && matches(p, this.filters)), Date.now(), this.repeatOwn));
  /** New Lichess puzzles come from the catalogue: no end. */
  lichessOn = $derived(this.sources.includes("lichess") && this.lichessReady);
  /** Counts for the head: due now, new, and later (puzzles that do not repeat not counted). */
  counts = $derived.by(() => {
    const now = Date.now();
    const kept = this.list.filter((p) => !isGone(p, this.repeatOwn));
    const due = kept.filter((p) => isDue(p, now, this.repeatOwn)).length;
    const fresh = kept.filter((p) => p.attempts === 0).length;
    return { due, fresh, later: kept.length - due - fresh };
  });
  /** When the next puzzle that is not due yet comes due. */
  nextDue = $derived(this.list.reduce<number | null>((min, p) => (p.attempts > 0 && !isGone(p, this.repeatOwn) && p.due_at !== null && p.due_at > Date.now() && (min === null || p.due_at < min) ? p.due_at : min), null));
  /** Themes of the source, for the filter (without the length tags). */
  themes = $derived(
    [...new Set([...this.all.filter((p) => this.sources.includes(p.source)).flatMap((p) => p.themes), ...(this.lichessOn ? this.lichessThemes : [])])]
      .filter(filterable)
      .sort(),
  );
  /** Themes a set can be of: those of your own puzzles, and every catalogue theme. */
  setThemes = $derived(
    [...new Set([...this.all.filter((p) => p.source === "game").flatMap((p) => p.themes), ...(this.lichessReady ? this.lichessThemes : [])])].filter(filterable).sort(),
  );
  /** Up to three weak motifs to start a set of. */
  setWeak = $derived(this.weak.filter((w) => this.setThemes.includes(w.theme)).slice(0, WEAK_SHOWN));
  /** Up to three weak motifs that the theme filter offers now. */
  weakOffered = $derived(this.weak.filter((w) => this.themes.includes(w.theme)).slice(0, WEAK_SHOWN));
  filtered = $derived(this.filters.kinds.length + this.filters.colors.length + this.filters.phases.length + (this.filters.theme ? 1 : 0));

  async load() {
    this.loading = true;
    this.error = null;
    try {
      const [game, lichess, db, themes] = await Promise.all([ipc.puzzlesList("game"), ipc.puzzlesList("lichess"), ipc.lichessDbStatus(), ipc.lichessThemes()]);
      this.all = [...(game ?? []), ...(lichess ?? [])];
      this.lichessReady = !!db?.installed;
      this.lichessThemes = themes ?? [];
      this.loaded = true;
      if (this.lichessOn) void this.loadRating();
      void ipc
        .puzzleWeakThemes()
        .then((w) => (this.weak = w ?? []))
        .catch(() => {});
      // Design checks in a plain browser: `?mode=clock3` (or clock5, lives, theme with `&set=fork`),
      // `&run=go`, `&run=over` or `&run=replay`.
      const dev = !inApp && import.meta.env.DEV && typeof location !== "undefined" ? new URLSearchParams(location.search) : null;
      const devMode = dev?.get("mode") as Mode | null;
      if (devMode && MODES.includes(devMode)) this.mode = devMode;
      if (devMode === "theme" && dev?.get("set")) this.setTheme = dev.get("set")!;
      if (this.mode !== "practice") {
        // Coming back to the screen keeps a run going.
        if (!this.run || this.pendingSet) this.setMode(this.mode);
        if (this.pendingSet) {
          this.pendingSet = false;
          await this.startRun();
        }
        if (dev?.get("run")) await this.devRun(dev.get("run")!);
        return;
      }
      if (!this.current || !this.all.some((p) => p.id === this.current?.id)) await this.next();
      // Design checks in a plain browser: `?pz=solved`, `?pz=mistake`, `?pz=failed`, `?pz=wrong`, `?pz=hint`, `?pz=done`, `?pz=filtered`.
      if (!inApp && import.meta.env.DEV && typeof location !== "undefined" && this.current) {
        // `&src=lichess`: only Lichess puzzles.
        if (new URLSearchParams(location.search).get("src") === "lichess") {
          this.sources = ["lichess"];
          await this.next();
        }
        const state = new URLSearchParams(location.search).get("pz");
        if (state === "solved" || state === "failed") {
          this.played = [...this.current.solution];
          this.status = state;
          this.result = state;
        } else if (state === "wrong") {
          this.status = "wrong";
          this.mistakes = 1;
        } else if (state === "done") {
          this.sources = ["game"];
          this.all = this.all.map((x) => ({ ...x, attempts: 1, step: 2, due_at: Date.now() + 3 * 86_400_000 }));
          await this.next();
        } else if (state === "hint") {
          this.hint = 2;
          this.helped = 2;
        } else if (state === "filtered") {
          this.setFilters((f) => (f.theme = "fork"));
        } else if (state === "mistake") {
          // Solved after a wrong move.
          this.played = [...this.current.solution];
          this.status = "solved";
          this.mistakes = 1;
          this.result = "mistake";
        }
      }
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  /** "Train …" from Insights: a theme set of that theme, started at once (once the puzzles are
   *  loaded, if they are not yet). */
  train(theme: string) {
    this.setCategory("puzzles");
    this.setTheme = theme;
    save(SET_THEME_KEY, theme);
    if (!this.loaded) {
      this.mode = "theme";
      save(MODE_KEY, "theme");
      this.pendingSet = true;
      return;
    }
    this.setMode("theme");
    void this.startRun();
  }

  setCategory(category: Category) {
    this.category = category;
    save(CATEGORY_KEY, category);
  }

  setFilters(change: (f: Filters) => void) {
    const next = $state.snapshot(this.filters) as Filters;
    change(next);
    this.filters = next;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Not kept for the next start.
    }
    this.lichessNone = false;
    // The puzzle on the board stays if it still matches and is not finished.
    if (!this.current || !matches(this.current, next) || this.finished) void this.next();
  }

  /** Folds or unfolds the settings. */
  toggleSettings(open = !this.settingsOpen) {
    this.settingsOpen = open;
    save(SETTINGS_OPEN_KEY, open);
  }

  /** Sets the sources at once (the choice row); none means both. */
  setSources(list: Source[]) {
    const next: Source[] = list.length ? list : ["game", "lichess"];
    if (next.length === this.sources.length && next.every((s) => this.sources.includes(s))) return;
    this.sources = next;
    save(SOURCES_KEY, next);
    this.lichessNone = false;
    if (this.lichessOn && !this.rating) void this.loadRating();
    if (!this.current || !this.sources.includes(this.current.source) || this.finished) void this.next();
  }

  /** Turns a source on or off; at least one stays on. */
  toggleSource(source: Source) {
    const on = this.sources.includes(source);
    if (on && this.sources.length === 1) return;
    this.sources = on ? this.sources.filter((s) => s !== source) : [...this.sources, source];
    save(SOURCES_KEY, this.sources);
    this.lichessNone = false;
    if (this.lichessOn && !this.rating) void this.loadRating();
    if (!this.current || !this.sources.includes(this.current.source) || this.finished) void this.next();
  }

  setDifficulty(d: Difficulty) {
    this.difficulty = d;
    save(DIFFICULTY_KEY, d);
    this.lichessNone = false;
  }

  async loadRating() {
    try {
      this.rating = await ipc.puzzleRating();
    } catch {
      // Shown again with the next rated attempt.
    }
  }

  get finished(): boolean {
    return this.status === "solved" || this.status === "failed";
  }

  /** The next puzzle: due ones from your games; new ones from your games; Lichess puzzles shown
   *  but not tried; a new one from the Lichess catalogue at your level; when practicing, those
   *  not due yet. Nothing comes back in the same session. `null` when
   *  nothing is left. */
  async next() {
    if (this.fetching) return;
    if (this.inSet) {
      // A set has no skipping: the next one once this one is done, the result after the last.
      if (!this.finished) return;
      const r = this.run!;
      if (r.items.length >= (r.info?.size || SET_SIZE)) await this.endRun();
      else await this.setNext();
      return;
    }
    if (this.mode !== "practice") return;
    this.clearTimers();
    const p = this.current;
    if (p && !this.finished) this.skipped.add(p.id);
    const now = Date.now();
    const done = new Set(this.session.map((s) => s.id));
    const repeat = this.repeatOwn;
    const open = (x: PuzzleItem) => !done.has(x.id) && !isGone(x, repeat) && (this.practice || x.attempts === 0 || isDue(x, now, repeat));
    const fresh = (x: PuzzleItem) => open(x) && !this.skipped.has(x.id);
    let next = this.list.find((x) => fresh(x) && isDue(x, now, repeat)) ?? null;
    next ??= this.list.find((x) => fresh(x) && x.attempts === 0) ?? null;
    if (!next && this.lichessOn && !this.lichessNone) next = await this.pickLichess();
    next ??= this.list.find(fresh) ?? null;
    if (!next) {
      // Only skipped ones are left: they come round again.
      next = this.list.find((x) => open(x) && x.id !== p?.id) ?? this.list.find(open) ?? null;
      this.skipped.clear();
    }
    this.begin(next);
  }

  /** A run is going on: unrated, moves checked on the screen, its puzzles not in your set. */
  get running(): boolean {
    return this.run?.phase === "running" && this.run.mode !== "theme";
  }

  /** A theme set is going on: played as practice, one after the other. */
  get inSet(): boolean {
    return this.run?.phase === "running" && this.run.mode === "theme";
  }

  /** A puzzle of a finished run or set is being played again, unrated. */
  get replaying(): boolean {
    return this.run?.phase === "over" && this.run.replay !== null;
  }

  /** Milliseconds left on a clock run's clock; `null` without one. */
  left(): number | null {
    const r = this.run;
    const seconds = r?.info?.seconds;
    if (!r || !seconds) return null;
    if (r.phase === "ready" || r.phase === "starting") return seconds * 1000;
    return Math.max(0, seconds * 1000 - (this.now - r.clockFrom));
  }

  /** Switches between practice, the runs and theme sets; a run or set going on ends (and counts). */
  setMode(mode: Mode) {
    if (this.running || this.inSet) void this.endRun();
    this.mode = mode;
    save(MODE_KEY, mode);
    if (RUN_MODES.includes(mode as RunMode)) {
      this.lastRun = mode as RunMode;
      save(LAST_RUN_KEY, mode);
    }
    this.clearTimers();
    if (mode === "practice") {
      this.run = null;
      this.begin(null);
      void this.next();
      return;
    }
    this.run = this.freshRun(mode);
    this.begin(null);
    void this.loadRunInfo();
  }

  private freshRun(mode: RunMode | "theme"): Run {
    const theme = mode === "theme" ? this.setTheme : null;
    return { mode, theme, phase: "ready", info: null, startedAt: 0, clockFrom: 0, queue: [], fetchFrom: 0, items: [], score: 0, mistakes: 0, saved: null, error: null, replay: null };
  }

  /** The theme of the next set (from the list or your weak motifs). */
  chooseSetTheme(theme: string) {
    if (this.inSet || !theme) return;
    this.setTheme = theme;
    save(SET_THEME_KEY, theme);
    if (this.mode !== "theme") return;
    this.run = this.freshRun("theme");
    this.begin(null);
    void this.loadRunInfo();
  }

  /** Whether a theme set of `theme` can find puzzles: in the catalogue, or among your own. */
  setAvailable(theme: string): boolean {
    return this.lichessReady || this.all.some((p) => p.source === "game" && p.themes.includes(theme));
  }

  /** The current mode's rules, your best and your last runs or sets. */
  private async loadRunInfo() {
    const r = this.run;
    if (!r) return;
    const same = () => this.run?.mode === r.mode && this.run.theme === r.theme;
    try {
      let info: RunRules | null = null;
      if (r.mode === "theme") {
        const set = await ipc.puzzleSetInfo(r.theme!);
        if (set) info = { seconds: null, lives: 0, size: set.size, best: set.best, recent: set.recent, ready: this.setAvailable(r.theme!) };
      } else {
        const run = await ipc.puzzleRunInfo(r.mode);
        if (run) info = { ...run, size: 0 };
      }
      if (same() && info) this.run = { ...this.run!, info };
    } catch (e) {
      if (same()) this.run = { ...this.run!, error: String(e) };
    }
  }

  /** Starts a run or set (again). */
  async startRun() {
    const r = this.run;
    if (!r || r.phase === "running" || r.phase === "starting") return;
    if (r.mode === "theme") return this.startSet(r);
    if (!r.info?.ready) return;
    this.clearTimers();
    this.run = { ...r, phase: "starting", queue: [], fetchFrom: 0, items: [], score: 0, mistakes: 0, saved: null, error: null, replay: null };
    try {
      const first = (await ipc.puzzleRunPuzzles(r.mode, 0, [])) ?? [];
      if (this.run?.mode !== r.mode || this.run.phase !== "starting") return;
      if (first.length === 0) {
        this.run = { ...this.run, phase: "ready", error: "no puzzles" };
        return;
      }
      this.now = performance.now();
      this.run = { ...this.run, phase: "running", startedAt: Date.now(), clockFrom: this.now, queue: first.slice(1), fetchFrom: first.length };
      this.startTicker();
      this.begin(first[0]);
    } catch (e) {
      if (this.run?.mode === r.mode) this.run = { ...this.run, phase: "ready", error: String(e) };
    }
  }

  private async startSet(r: Run) {
    this.clearTimers();
    this.run = { ...r, phase: "running", startedAt: Date.now(), items: [], score: 0, mistakes: 0, saved: null, error: null, replay: null };
    await this.setNext();
  }

  /** The set's next puzzle: your own puzzles of the theme that are due or new, then one from
   *  the catalogue at your level, then your own that are not due yet. */
  private async setNext() {
    const r = this.run;
    if (!r || !this.inSet || !r.theme) return;
    const theme = r.theme;
    const used = new Set(r.items.map((i) => i.puzzle_id));
    const now = Date.now();
    const own = ordered(
      this.all.filter((p) => p.source === "game" && p.themes.includes(theme) && !used.has(p.id) && !isGone(p, this.repeatOwn)),
      now,
      this.repeatOwn,
    );
    let next = own.find((p) => p.attempts === 0 || isDue(p, now, this.repeatOwn)) ?? null;
    if (!next && this.lichessReady) {
      this.fetching = true;
      try {
        next = await ipc.puzzleNextLichess({ kinds: [], colors: [], phases: [], theme, difficulty: this.difficulty });
        if (next) this.all = [...this.all, next];
      } catch (e) {
        if (this.run) this.run = { ...this.run, error: String(e) };
      } finally {
        this.fetching = false;
      }
    }
    next ??= own[0] ?? null;
    // The set was ended or changed while the puzzle was fetched.
    if (!this.inSet || this.run!.theme !== theme || this.run!.startedAt !== r.startedAt) return;
    if (!next) {
      // Nothing left of this theme: the set ends here (not stored without a puzzle).
      if (r.items.length === 0) {
        this.run = { ...this.run!, phase: "ready", error: null, info: this.run!.info ? { ...this.run!.info, ready: false } : null };
        this.begin(null);
      } else void this.endRun();
      return;
    }
    this.begin(next);
  }

  private startTicker() {
    this.stopTicker();
    if (!this.run?.info?.seconds) return;
    this.ticker = setInterval(() => {
      this.now = performance.now();
      if (this.left() === 0) void this.endRun();
    }, 100);
  }

  private stopTicker() {
    if (this.ticker) clearInterval(this.ticker);
    this.ticker = null;
  }

  /** More puzzles along the ramp, before the queue runs out. */
  private refill() {
    const r = this.run;
    if (!r || r.mode === "theme" || this.refilling) return;
    const mode = r.mode;
    const exclude = [...r.items.map((i) => i.puzzle.external_id), ...r.queue.map((q) => q.external_id)].filter((x): x is string => !!x);
    const from = r.fetchFrom;
    this.refilling = ipc
      .puzzleRunPuzzles(mode, from, exclude)
      .then((more) => {
        if (this.run !== null && this.run.phase === "running" && this.run.fetchFrom === from) {
          this.run = { ...this.run, queue: [...this.run.queue, ...(more ?? [])], fetchFrom: from + (more?.length ?? 0) };
        }
      })
      .catch((e) => {
        if (this.run) this.run = { ...this.run, error: String(e) };
      })
      .finally(() => (this.refilling = null));
  }

  /** The run's next puzzle. */
  private async runNext() {
    if (!this.running) return;
    if (this.run!.queue.length < RUN_REFILL) this.refill();
    if (this.run!.queue.length === 0 && this.refilling) await this.refilling;
    const r = this.run;
    if (!r || r.phase !== "running") return;
    const [next, ...rest] = r.queue;
    if (!next) {
      void this.endRun();
      return;
    }
    this.run = { ...r, queue: rest };
    this.begin(next);
  }

  /** A run's puzzle is done: solved, or lost with a life. */
  private runResult(result: "solved" | "failed") {
    const r = this.run;
    const p = this.current;
    if (!r || !this.running || !p) return;
    const item = { lichess_id: p.external_id, puzzle_id: null, rating: p.rating, result, ms: Date.now() - this.startedAt, puzzle: p };
    const mistakes = r.mistakes + (result === "failed" ? 1 : 0);
    this.run = { ...r, items: [...r.items, item], score: r.score + (result === "solved" ? 1 : 0), mistakes };
    this.result = result;
    if (mistakes >= (r.info?.lives ?? 3)) {
      this.later(() => void this.endRun(), WRONG_MS);
      return;
    }
    this.later(() => void this.runNext(), result === "solved" ? RUN_NEXT_MS : WRONG_MS);
  }

  /** A set's puzzle is done (already recorded as an attempt): solved in any way counts, the
   *  first try apart. */
  private setResult(p: PuzzleItem, result: Result) {
    const r = this.run;
    if (!r || !this.inSet) return;
    const item = { lichess_id: null, puzzle_id: p.id, rating: p.rating, result, ms: Date.now() - this.startedAt, puzzle: p };
    this.run = { ...r, items: [...r.items, item], score: r.score + (result !== "failed" ? 1 : 0), mistakes: r.mistakes + (result !== "solved" ? 1 : 0) };
  }

  /** Ends the run or set (all lives lost, the clock, the set's last puzzle, Esc or "End") and
   *  stores it. */
  async endRun() {
    const r = this.run;
    if (!r || r.phase !== "running") return;
    this.stopTicker();
    this.clearTimers();
    this.wrongMove = null;
    if (r.mode !== "theme" && (this.status === "solving" || this.status === "wrong" || this.status === "checking")) this.status = "failed";
    const ended = { ...r, phase: "over" as const };
    this.run = ended;
    if (r.mode === "theme" && !this.finished) this.begin(null);
    if (ended.items.length === 0) return;
    const record = {
      mode: r.mode,
      theme: r.theme,
      started_at: r.startedAt,
      ended_at: Date.now(),
      score: r.score,
      mistakes: r.mistakes,
      items: r.items.map(({ puzzle: _, ...i }) => i),
    };
    try {
      const saved = r.mode === "theme" ? await ipc.puzzleSetFinish(record) : await ipc.puzzleRunFinish(record);
      if (this.run?.mode === r.mode && this.run.phase === "over") this.run = { ...this.run, saved: saved ?? null };
      void this.loadRunInfo();
    } catch (e) {
      if (this.run?.mode === r.mode) this.run = { ...this.run, error: String(e) };
    }
  }

  /** Plays a puzzle of the finished run or set again, unrated. */
  replay(index: number) {
    const r = this.run;
    const item = r?.items[index];
    if (!r || r.phase !== "over" || !item) return;
    this.clearTimers();
    this.run = { ...r, replay: index };
    this.begin(item.puzzle);
  }

  /** Back from playing a puzzle again to the run's result. */
  endReplay() {
    const r = this.run;
    if (!r || r.replay === null) return;
    this.clearTimers();
    this.run = { ...r, replay: null };
    this.begin(null);
  }

  /** Design checks: a run going (two solved, one lost) or over. */
  private async devRun(state: string) {
    while (!this.run?.info) await new Promise((r) => setTimeout(r, 20));
    await this.startRun();
    if (this.run?.mode === "theme") {
      for (const result of ["solved", "mistake", "failed", "solved", "hint"] as const) {
        if (!this.current) break;
        this.setResult(this.current, result);
        await this.setNext();
      }
      if (state !== "go") await this.endRun();
    } else {
      for (const result of ["solved", "solved", "failed", "solved"] as const) {
        this.runResult(result);
        this.clearTimers();
        await this.runNext();
      }
      if (state !== "go") {
        this.runResult("failed");
        this.runResult("failed");
        this.clearTimers();
        await this.endRun();
      }
    }
    if (state === "replay") this.replay(2);
  }

  /** A new Lichess puzzle near your rating that passes the filters. */
  private async pickLichess(): Promise<PuzzleItem | null> {
    this.fetching = true;
    try {
      const f = this.filters;
      const item = await ipc.puzzleNextLichess({ kinds: f.kinds, colors: f.colors, phases: f.phases, theme: f.theme || null, difficulty: this.difficulty });
      if (!item) {
        this.lichessNone = true;
        return null;
      }
      this.all = [...this.all, item];
      return item;
    } catch (e) {
      this.error = String(e);
      return null;
    } finally {
      this.fetching = false;
    }
  }

  /** After the due and new puzzles: those not due yet (solving them early does not move them on). */
  practiceMore() {
    this.practice = true;
    void this.next();
  }

  private begin(p: PuzzleItem | null) {
    this.current = p;
    this.played = [];
    this.status = "solving";
    this.wrongMove = null;
    this.mistakes = 0;
    this.hint = 0;
    this.helped = 0;
    this.result = null;
    this.dueAt = null;
    this.ratingChange = null;
    this.stronger = null;
    this.otherMate = false;
    this.checkError = null;
    this.startedAt = Date.now();
  }

  /** The position on the board (with a wrong move shown for a moment). */
  fen(): string {
    const p = this.current;
    if (!p) return "8/8/8/8/8/8/8/8 w - - 0 1";
    const pos = setup(p.fen);
    for (const uci of this.wrongMove ? [...this.played, this.wrongMove] : this.played) {
      const move = legal(pos, uci);
      if (move) pos.play(move);
    }
    return makeFen(pos.toSetup());
  }

  private position(): Position | null {
    return this.current ? setup(this.fen()) : null;
  }

  /** The solver's color: the board is seen from that side. */
  solver(): Color {
    return this.current ? sideOf(this.current.fen) : "white";
  }

  turn(): Color {
    return this.position()?.turn ?? "white";
  }

  inCheck(): boolean {
    return this.position()?.isCheck() ?? false;
  }

  lastMove(): [string, string] | undefined {
    const uci = this.wrongMove ?? this.played.at(-1) ?? this.current?.last_move ?? null;
    return uci ? [uci.slice(0, 2), uci.slice(2, 4)] : undefined;
  }

  /** Legal moves while the solver is to move and the puzzle runs. */
  dests(): Map<string, string[]> {
    const pos = this.position();
    if (!pos || this.wrongMove || !(this.status === "solving" || this.status === "wrong") || pos.turn !== this.solver()) return new Map();
    // After a run or set, the board only moves when a puzzle is played again.
    if (this.mode !== "practice" && !this.running && !this.inSet && !this.replaying) return new Map();
    return chessgroundDests(pos);
  }

  /** The solver move being asked for (0 = first). */
  step(): number {
    return Math.floor(this.played.length / 2);
  }

  /** The solution move asked for now, while the solver is to move. */
  private asked(): string | null {
    if (!this.current || this.finished || this.played.length % 2 === 1) return null;
    return this.current.solution[this.played.length] ?? null;
  }

  /** Hint 1: the square of the piece to move. */
  hintSquare(): string | null {
    const uci = this.asked();
    return this.hint >= 1 && uci ? uci.slice(0, 2) : null;
  }

  /** Hint 2: the move itself. */
  hintMove(): [string, string] | null {
    const uci = this.asked();
    return this.hint >= 2 && uci ? [uci.slice(0, 2), uci.slice(2, 4)] : null;
  }

  /** With hint 2, the promotion piece of the move asked for ("q", "r", "b", "n"). */
  hintPromotion(): string | null {
    const uci = this.asked();
    return this.hint >= 2 && uci && uci.length > 4 ? uci[4] : null;
  }

  hintNext() {
    if (!this.asked() || this.running) return;
    this.hint = Math.min(2, this.hint + 1);
    this.helped = Math.max(this.helped, this.hint);
  }

  /** A move on the board. */
  async play(orig: string, dest: string, promotion?: string) {
    const p = this.current;
    const pos = this.position();
    if (!p || !pos || !(this.status === "solving" || this.status === "wrong")) return;
    const at = this.played.length;
    const expected = p.solution[at];
    // A promotion is to the piece picked on the board, so underpromotions count.
    let uci = `${orig}${dest}${promotion ?? ""}`;
    const move = legal(pos, uci) ?? legal(pos, `${uci.slice(0, 4)}q`);
    if (!move) return;
    if (!legal(pos, uci)) uci = `${uci.slice(0, 4)}q`;
    const san = makeSan(pos, move);
    if (uci === expected) {
      this.advance(uci, san);
      return;
    }
    // Every mate counts.
    const after = pos.clone();
    after.play(move);
    if (after.isCheckmate()) {
      this.otherMate = true;
      this.played = [...this.played, uci];
      sounds.play(soundFor(san, true));
      this.finish();
      return;
    }
    if (this.running) {
      // A run checks as Lichess does: no engine, the move is wrong.
      this.wrongMove = uci;
      this.status = "failed";
      sounds.play(soundFor(san, false));
      sounds.play("wrong");
      this.runResult("failed");
      return;
    }
    if (this.replaying && p.id === 0) {
      // A run's puzzle played again: checked the same way, but try again as in practice.
      this.wrongMove = uci;
      this.mistakes++;
      this.status = "wrong";
      sounds.play(soundFor(san, false));
      sounds.play("wrong");
      this.later(() => (this.wrongMove = null), WRONG_MS);
      return;
    }
    this.status = "checking";
    this.wrongMove = uci;
    this.checkError = null;
    sounds.play(soundFor(san, false));
    try {
      const verdict = await ipc.puzzleCheck(p.id, at / 2, uci);
      if (this.current?.id !== p.id) return;
      if (verdict?.accepted) {
        this.stronger = makeSan(pos, legal(pos, expected)!);
        this.wrongMove = null;
        this.played = [...this.played, uci];
        this.finish();
        return;
      }
      this.mistakes++;
      this.status = "wrong";
      sounds.play("wrong");
    } catch (e) {
      if (this.current?.id !== p.id) return;
      this.checkError = String(e);
      this.mistakes++;
      this.status = "wrong";
    }
    this.later(() => (this.wrongMove = null), WRONG_MS);
  }

  private advance(uci: string, san: string) {
    const p = this.current;
    if (!p) return;
    this.played = [...this.played, uci];
    if (this.played.length >= p.solution.length) {
      sounds.play(soundFor(san, true));
      this.finish();
      return;
    }
    sounds.step(soundFor(san, false));
    this.status = "solving";
    this.hint = 0;
    // The opponent's reply.
    this.later(() => {
      if (this.current?.id !== p.id) return;
      const reply = p.solution[this.played.length];
      const pos = this.position();
      const move = pos && legal(pos, reply);
      if (!pos || !move) return;
      const replySan = makeSan(pos, move);
      this.played = [...this.played, reply];
      sounds.step(soundFor(replySan, false));
    }, this.running ? RUN_REPLY_MS : REPLY_MS);
  }

  private finish() {
    const p = this.current;
    if (!p) return;
    if (this.running) {
      this.status = "solved";
      sounds.play("correct");
      this.runResult("solved");
      return;
    }
    if (this.replaying) {
      // Played again: unrated, nothing recorded.
      this.status = "solved";
      this.result = resultOf(this.helped, this.mistakes);
      if (this.result !== "failed") sounds.play("correct");
      return;
    }
    const result = resultOf(this.helped, this.mistakes);
    this.status = "solved";
    if (result !== "failed") sounds.play("correct");
    this.record(p, result);
  }

  /** Plays the rest of the solution on the board; the puzzle counts as failed. */
  showSolution() {
    const p = this.current;
    if (!p || this.finished || this.running) return;
    this.clearTimers();
    this.wrongMove = null;
    // Back to the last position on the solution's path.
    const onPath = this.played.findIndex((u, i) => u !== p.solution[i]);
    if (onPath >= 0) this.played = this.played.slice(0, onPath);
    this.status = "failed";
    if (this.replaying) this.result = "failed";
    else this.record(p, "failed");
    const rest = p.solution.slice(this.played.length);
    rest.forEach((uci, i) => {
      this.later(() => {
        if (this.current?.id !== p.id) return;
        const pos = this.position();
        const move = pos && legal(pos, uci);
        if (!pos || !move) return;
        const san = makeSan(pos, move);
        this.played = [...this.played, uci];
        sounds.step(soundFor(san, false));
      }, REPLY_MS * (i + 1));
    });
  }

  private record(p: PuzzleItem, result: Result) {
    this.result = result;
    this.setResult(p, result);
    this.session = [...this.session, { id: p.id, result }];
    const seconds = Math.round((Date.now() - this.startedAt) / 1000);
    const update = (patch: Partial<PuzzleItem>) => {
      this.all = this.all.map((x) => (x.id === p.id ? { ...x, ...patch } : x));
      if (this.current?.id === p.id) this.current = this.all.find((x) => x.id === p.id) ?? this.current;
    };
    update({ attempts: p.attempts + 1, solved: p.solved + (result === "solved" ? 1 : 0), last_result: result });
    void ipc
      .puzzleAttempt(p.id, result, seconds)
      .then((progress) => {
        if (!progress) return;
        update({ step: progress.step, due_at: progress.due_at, retired: progress.retired });
        if (this.current?.id === p.id) {
          // Only your own puzzles come back, and only with the setting on.
          this.dueAt = progress.retired || p.source !== "game" || !this.repeatOwn ? null : progress.due_at;
          if (progress.rating) this.ratingChange = progress.rating[1] - progress.rating[0];
        }
        if (progress.rating) void this.loadRating();
      })
      .catch(() => {});
  }

  private later(f: () => void, ms: number) {
    this.timers.push(setTimeout(f, ms));
  }

  private clearTimers() {
    for (const t of this.timers) clearTimeout(t);
    this.timers = [];
  }
}

export const puzzles = new PuzzleStore();
