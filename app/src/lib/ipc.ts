// Typed access to the Rust side. Outside the desktop app (plain browser, e.g. design checks)
// there is no Tauri; calls then resolve to `null` so the UI still renders.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DeviationId } from "./whatIf.svelte";
import type { Idea, MoveIdea } from "./lesson";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

export type Platform = "chesscom" | "lichess";
/** An opening lesson. */
export interface Lesson {
  side: Side;
  uci: string[];
  ideas: MoveIdea[];
  /** What opponents often play instead of the lesson's move, the most frequent first. */
  deviations: Deviation[];
}

/** One move of the opponent off the lesson's line, with your answer (moves in UCI). */
/** A move of yours that leads into a position a lesson teaches: always right. */
export interface Lead {
  by: string;
  /** The moves up to that position; none when it is reached at once. */
  then: string[];
  /** The opening it leads into; null for the way back into the same lesson. */
  name: string | null;
  /** Right, but the explained answer is clearly stronger. */
  weaker: boolean;
}

export interface Deviation {
  id: DeviationId;
  /** The lesson's moves up to there. */
  before: string[];
  their: string;
  /** The answer that is explained. */
  answer: string;
  /** The other good answers, as right as the explained one. */
  good: string[];
  /** Playable, but there is a stronger move. */
  playable: string[];
  /** Moves to avoid there: often the lesson's own next one. */
  avoid: string[];
  /** How it may go on after the answer. */
  more: string[];
  /** Of 100 games that start with the lesson's first moves, how many leave it here. */
  share: number;
  /** Your moves that lead into a lesson, this one or another opening's. */
  leads: Lead[];
  /** Right as moves of the opening itself, though the explained answer is stronger. */
  own: string[];
}

/** Play's keys: Ctrl+Shift+F, F11, and Esc in full screen. */
export type Shortcut = "toggle-sidebar" | "toggle-fullscreen" | "leave-fullscreen";

export type StartScreen = "play-chesscom" | "play-lichess" | "last";
export type Theme = "system" | "light" | "dark";

/** The voice of the review's explanations. */
export type Voice = "standard" | "burl" | "mila";

/** When the review shows the engine's best move (Settings → Review). */
export type BestMove = "click" | "now";

export interface Settings {
  onboarded: boolean;
  ui: {
    theme: Theme;
    start: StartScreen;
    font_size: number;
    keyboard_hints: boolean;
  };
  accounts: Record<Platform, string | null>;
  engine: {
    /** `null`: search automatically. */
    path: string | null;
    threads: number;
    hash_mb: number;
  };
  import: {
    sync_on_start: boolean;
    my_names: string[];
  };
  analysis: {
    /** Which games are analyzed in the background; an opened game always is. */
    auto: "off" | "new" | "all";
    /** Background analysis processes (one thread each, low priority). */
    processes: number;
    depth: "fast" | "standard" | "deep";
    limits: { excellent: number; good: number; inaccuracy: number; mistake: number };
    /** Nodes per solver move of the puzzle check. */
    puzzle_nodes: number;
  };
  sound: {
    enabled: boolean;
    /** 0 to 100. */
    volume: number;
  };
  puzzles: {
    /** Puzzles from your games come back at 1, 3, 7, 21 and 60 days; off: shown once. */
    repeat_own: boolean;
  };
  openings: {
    /** After a learned line, 5 moves against Stockfish. */
    play_on: boolean;
    /** The explorer's rating band; `null` until asked (the first time it has data). */
    explorer_band: ExplorerBand | null;
    explorer_speed: ExplorerSpeed;
  };
  review: {
    /** Who speaks in the explanations: no coach (the standard sentences), Burl or Mila. */
    voice: Voice;
    /** "click": the engine's best move hidden until asked for (B); "now": shown at once. */
    best_move: BestMove;
  };
  endgames: {
    /** A folder with Syzygy tables you already have, read along with the downloaded ones. */
    folder: string | null;
    /** Ask the Lichess tablebase about your own positions with 6 or 7 pieces (off by default). */
    lichess_api: boolean;
  };
  /** The update hint (Windows only). */
  updates: {
    /** Ask GitHub once a day whether a newer version is out; null until the user has answered. */
    check: boolean | null;
    /** The version whose hint was closed; it stays hidden until a newer one is out. */
    dismissed: string | null;
  };
}

// ---------- Games ----------

export type Source = "chesscom" | "lichess" | "pgn";
export type TimeClass = "ultrabullet" | "bullet" | "blitz" | "rapid" | "classical" | "daily";
export type Outcome = "win" | "draw" | "loss";
export type Side = "white" | "black";

export interface GameFilter {
  sources: Source[];
  time_classes: TimeClass[];
  outcomes: Outcome[];
  colors: Side[];
  /** `true` rated, `false` casual. */
  rated: boolean[];
  from: number | null;
  to: number | null;
  query: string | null;
  /** `false` leaves games against a computer out, `true` keeps only those. */
  computers?: boolean | null;
  /** Only these games (a selection from Insights). */
  ids?: number[] | null;
}

// ---------- Insights ----------

/** Wins, draws and losses with the score (0..1) and its 95 % range. */
export interface Tally {
  won: number;
  drawn: number;
  lost: number;
  score: number;
  low: number;
  high: number;
}

/** A group of games: `key` names it for the wording, `ids` are its games. */
export interface InsightGroup {
  key: string;
  tally: Tally;
  ids: number[];
}

export interface Mean {
  mean: number;
  low: number;
  high: number;
  n: number;
}

export interface Average {
  mean: number;
  n: number;
}

export interface RatingPool {
  source: Source;
  time_class: TimeClass | null;
  ids: number[];
  /** Played at and the user's rating after the game, oldest first. */
  points: [number, number][];
  /** The first this many points are a provisional rating. */
  provisional: number;
}

export interface LastGame {
  id: number;
  played_at: number;
  outcome: Outcome;
  color: Side;
  opponent: string;
  opening: string | null;
  accuracy: number | null;
}

export interface OpeningRow {
  /** `null`: "Other" as a family, "no variation" as a variation. */
  name: string | null;
  group: InsightGroup;
  accuracy: Average | null;
  opening_accuracy: Average | null;
  children: OpeningRow[];
}

export interface InsightsReport {
  games: number;
  analyzed: number;
  overview: {
    score: InsightGroup;
    accuracy: { mean: Mean; running: number[]; recent: Mean | null; before: Mean | null; ids: number[] } | null;
    pools: RatingPool[];
    last: LastGame[];
    /** The three biggest issues (fewer when fewer are clear), strongest first. */
    issues: Issue[];
    /** The latest Mistakes, Misses and Blunders (newest first), and all of them. */
    latest: MiniBoard[];
    mistakes: MoveRef[];
  };
  results: {
    colors: InsightGroup[];
    time_classes: { group: InsightGroup; controls: [number, number][] }[];
    strength: InsightGroup[];
    won_by: InsightGroup[];
    lost_by: InsightGroup[];
    drawn_by: InsightGroup[];
  };
  openings: { white: OpeningRow[]; black: OpeningRow[] };
  accuracy: { games: AccuracyPoint[]; phases: PhaseAccuracy[]; open_moves: number; decided_moves: number };
  time: TimeTab;
  motifs: MotifsTab;
  findings: Findings;
}

/** A position from one of the user's games (a move of theirs), as a small board. */
export interface MiniBoard {
  game: number;
  ply: number;
  played_at: number;
  opponent: string;
  color: Side;
  class: "mistake" | "miss" | "blunder";
  fen: string;
  last: string | null;
  arrow: string | null;
  /** The class symbol goes on the last move's target square. */
  badge: boolean;
}

export interface MotifSeries {
  theme: string;
  allowed: MoveRef[];
  missed: MoveRef[];
  allowed_rate: number[];
  missed_rate: number[];
  allowed_boards: MiniBoard[];
  missed_boards: MiniBoard[];
}

export interface MotifsTab {
  analyzed: number;
  by_quarter: boolean;
  periods: { from: number; to: number; games: number }[];
  top: MotifSeries[];
  rest: { theme: string; allowed: MoveRef[]; missed: MoveRef[] }[];
}

export interface Share {
  k: number;
  n: number;
  rate: number;
  low: number;
  high: number;
}

export interface FamilyScore {
  family: string;
  color: Side;
  tally: Tally;
  ids: number[];
}

export type Finding =
  | { kind: "phase"; low: GamePhase; high: GamePhase; low_mean: Mean; high_mean: Mean; ids: number[] }
  | { kind: "clock"; low: Share; high: Share; line_ms: number | null; moves: MoveRef[] }
  | { kind: "fast"; fast: Share; calm: Share; moves: MoveRef[] }
  | { kind: "color"; low: Side; low_tally: Tally; high_tally: Tally; ids: number[] }
  | { kind: "opening"; family: FamilyScore; rest: Tally }
  | { kind: "openings"; best: FamilyScore; worst: FamilyScore }
  | { kind: "motif"; theme: string; missed: boolean; share: Share; games: number; analyzed: number; next_theme: string; next_missed: boolean; next: Share; moves: MoveRef[] };

export interface MotifTrend {
  theme: string;
  early: number;
  late: number;
  early_games: number;
  late_games: number;
  clear: boolean;
}

export interface Findings {
  accuracy: Finding | null;
  results: Finding | null;
  openings: Finding | null;
  time: Finding | null;
  motifs: MotifTrend | null;
}

export interface Issue {
  area: "accuracy" | "time" | "results" | "openings" | "motifs";
  z: number;
  finding: Finding;
}

export type GamePhase = "opening" | "middlegame" | "endgame";

export interface AccuracyPoint {
  id: number;
  played_at: number;
  opponent: string;
  game: number | null;
  opening: number | null;
  middlegame: number | null;
  endgame: number | null;
}

export interface PhaseAccuracy {
  phase: GamePhase;
  mean: Mean | null;
  values: number[];
  ids: number[];
}

/** A move, for the click-through: the review opens at it. */
export interface MoveRef {
  game: number;
  ply: number;
}

/** Mistake, Miss or Blunder among the analyzed moves of a bucket, with its 95 % range. */
export interface Bucket {
  key: string;
  moves: number;
  bad: MoveRef[];
  rate: number;
  low: number;
  high: number;
}

export interface PhaseTime {
  phase: GamePhase;
  moves: number;
  q1_ms: number;
  median_ms: number;
  q3_ms: number;
  left_at_start_ms: number;
  games: number;
}

export interface ControlTime {
  base_s: number;
  increment_s: number;
  games: number;
  analyzed: number;
  phases: PhaseTime[];
}

export interface TimeTab {
  timed: number;
  controls: ControlTime[];
  trouble: InsightGroup;
  calm: InsightGroup;
  lost_on_time: number[];
  lost_on_time_better: number[];
  lost_on_time_analyzed: number;
  by_clock: Bucket[];
  by_move_time: Bucket[];
  /** Analyzed moves in open positions behind the buckets, and those left out as decided. */
  analyzed_moves: number;
  decided_moves: number;
}

/** The sources and time classes there are games for, and whether some are against computers. */
/** The user's rating in one pool (platform and time control), see `games_rating_lines`. */
export interface RatingLine {
  source: Source;
  time_class: TimeClass;
  games: number;
  /** Of the last 60 rated games, how many are in this pool. */
  recent: number;
  /** The last 20: played at, rating after the game, outcome; oldest first. */
  points: [number, number, Outcome | null][];
}

export interface FilterOptions {
  sources: Source[];
  time_classes: TimeClass[];
  computers: boolean;
}

/** Games whose only rating is an earlier one (another model or other settings). */
export interface OutdatedGames {
  games: number;
  /** Those the background analysis will take without being asked again. */
  waiting: number;
  /** Milliseconds to rate them all again; null without a measured speed. */
  ms: number | null;
}

export interface InsightsPayload {
  report: InsightsReport;
  options: FilterOptions;
  /** Left out of the accuracy until they are rated again. */
  outdated: OutdatedGames;
  /** Half-moves of the games never analyzed. */
  rest_plies: number;
  /** The background analysis takes all of those without being asked (again). */
  rest_waiting: boolean;
  /** Measured time per half-move of a first analysis (null before any). */
  ms_per_ply: number | null;
}

export interface Cursor {
  played_at: number;
  id: number;
}

export interface PlayerRow {
  name: string;
  rating_before: number | null;
  rating_after: number | null;
  rating_before_estimated: boolean;
}

export interface GameRow {
  id: number;
  source: Source;
  url: string | null;
  variant: "standard" | "chess960" | "from-position";
  rated: boolean | null;
  time_class: TimeClass | null;
  time_control: string | null;
  base_s: number | null;
  increment_s: number | null;
  days_per_turn: number | null;
  white: PlayerRow;
  black: PlayerRow;
  user_color: Side | null;
  outcome: Outcome | null;
  result: "1-0" | "0-1" | "1/2-1/2";
  termination: string;
  eco: string | null;
  opening_name: string | null;
  played_at: number;
  /** How exact `played_at` is: PGN files may know only the day, month or year. */
  date_precision: "time" | "day" | "month" | "year";
  ply_count: number;
  /** Newest analysis: queued, running, done, failed, cancelled; `null` if never queued. */
  analysis: "queued" | "running" | "done" | "failed" | "outdated" | null;
  user_accuracy: number | null;
  vs_computer: boolean;
}

export interface GamePage {
  rows: GameRow[];
  next: Cursor | null;
}

export interface Summary {
  total: number;
  won: number;
  drawn: number;
  lost: number;
}

export interface GameDetail {
  game: GameRow;
  pgn: string;
  initial_fen: string | null;
  started_at: number | null;
  ended_at: number | null;
  moves: { san: string; uci: string; clock_ms: number | null }[];
}

export type FetchErrorKind = "cancelled" | "not-found" | "rate-limited" | "network" | "unexpected" | "store";
export interface FetchError {
  kind: FetchErrorKind;
  detail?: string;
}

export type SyncPhase = "idle" | "waiting" | "running" | "paused" | "done" | "cancelled" | "failed";

export interface AccountSync {
  platform: Platform;
  account: string;
  phase: SyncPhase;
  step: { done: number; total: number; label: string } | null;
  received: number;
  added: number;
  skipped: number;
  paused_seconds: number | null;
  error: FetchError | null;
  last_finished_at: number | null;
}

export interface SyncStatus {
  running: boolean;
  accounts: AccountSync[];
}

export interface PgnFileInfo {
  path: string;
  name: string;
  games: number;
  error: string | null;
}

export interface Inspection {
  files: PgnFileInfo[];
  games: number;
  matched: number;
  names: { name: string; games: number }[];
}

export interface ImportReport {
  files: number;
  added: number;
  duplicate: number;
  skipped: number;
  problems: { file: string; game: number; reason: string }[];
}

export type LiveScore = { kind: "cp" | "mate"; value: number };

export type MoveClassId =
  | "brilliant" | "great" | "best" | "excellent" | "good" | "book" | "forced"
  | "inaccuracy" | "mistake" | "miss" | "blunder";

export interface EngineLine {
  /** From the side to move's point of view. */
  score: LiveScore;
  pv: string[];
  depth: number;
}

export interface MoveReview {
  ply: number;
  color: Side;
  best_uci: string | null;
  ep_before: number;
  ep_after: number;
  ep_loss: number;
  class: MoveClassId;
  is_only_move: boolean;
  is_key_moment: boolean;
  accuracy: number;
  phase: "opening" | "middlegame" | "endgame";
}

export interface PlayerReview {
  color: Side;
  accuracy: number | null;
  accuracy_opening: number | null;
  accuracy_middlegame: number | null;
  accuracy_endgame: number | null;
}

export interface StoredReview {
  analysis_id: number;
  status: "queued" | "running" | "done" | "failed" | "outdated";
  review: { moves: MoveReview[]; players: PlayerReview[]; middlegame_ply: number | null; endgame_ply: number | null } | null;
  /** Engine lines per position (0 = start), best first. */
  lines: EngineLine[][];
}

// ---------- Move explanations ----------

export type PieceName = "pawn" | "knight" | "bishop" | "rook" | "queen" | "king";

/** A piece on a square, as a fact names it. */
export interface PieceAt {
  piece: PieceName;
  square: string;
  color: "white" | "black";
}

/** A line of a fact: SAN and UCI from half-move `from_ply` (1 = White's first move). */
/** A puzzle as the Puzzles screen shows it. */
export interface PuzzleItem {
  id: number;
  source: "game" | "lichess";
  fen: string;
  /** UCI: solver, reply, …, solver. */
  solution: string[];
  kind: "win" | "hold";
  themes: string[];
  phase: "opening" | "middlegame" | "endgame" | null;
  /** The first move's score, solver's view. */
  score: LiveScore | null;
  /** Why the first move works (a fact of the move explanations), if proven. */
  reason: Fact | null;
  /** The opponent's move that led here (UCI). */
  last_move: string | null;
  game: {
    id: number;
    opponent: string;
    vs_computer: boolean;
    played_at: number;
    date_precision: string;
    /** The user's move: half-moves from the game's start, counting it. */
    ply: number;
    /** The move the user played (SAN). */
    played: string;
  } | null;
  attempts: number;
  solved: number;
  last_result: "solved" | "mistake" | "hint" | "failed" | null;
  /** Repetition: the step (0 = never tried; 1–5 = 1, 3, 7, 21, 60 days) and when it is due. */
  step: number;
  due_at: number | null;
  /** A Lichess puzzle solved cleanly the first time: not repeated. */
  retired: boolean;
  /** Lichess: the puzzle's rating and its game on lichess.org. */
  rating: number | null;
  source_url: string | null;
  /** Lichess: the puzzle's id in the catalogue. */
  external_id: string | null;
}

/** Puzzle runs: "Against the clock" (3 or 5 minutes) and "Three lives". */
export type RunMode = "clock3" | "clock5" | "lives";

export interface RunSummary {
  id: number;
  mode: RunMode | "theme";
  theme: string | null;
  started_at: number;
  ended_at: number;
  score: number;
  mistakes: number;
  /** How many puzzles it showed. */
  puzzles: number;
}

export interface RunInfo {
  /** The clock in seconds; null for Three lives. */
  seconds: number | null;
  lives: number;
  best: number | null;
  recent: RunSummary[];
  /** The Lichess puzzles are downloaded (runs need them). */
  ready: boolean;
}

/** A theme set: its size, your best and your last sets of a theme. */
export interface SetInfo {
  size: number;
  best: number | null;
  recent: RunSummary[];
}

export interface RunItem {
  lichess_id: string | null;
  puzzle_id: number | null;
  rating: number | null;
  result: "solved" | "mistake" | "hint" | "failed";
  ms: number | null;
}

export interface RunRecord {
  mode: RunMode | "theme";
  theme: string | null;
  started_at: number;
  ended_at: number;
  score: number;
  mistakes: number;
  items: RunItem[];
}

export interface RunSaved {
  id: number;
  best_before: number | null;
  best: number;
}

/** The Lichess puzzle database: download, import, update check. */
export interface LichessDbStatus {
  phase: "idle" | "checking" | "downloading" | "paused" | "importing" | "failed";
  downloaded: number;
  total: number | null;
  import_read: number;
  rows: number;
  kept: number;
  error: string | null;
  installed: { puzzles: number; file_date: string | null; imported_at: number | null; bytes: number } | null;
  update: { file_date: string | null; size: number | null } | null;
  checked_at: number | null;
  /** Bytes of a stopped download on disk. */
  partial: number;
}

/** The opening explorer: Lichess players' rating band (the mean
 *  of both players' ratings) and time control. */
export type ExplorerBand = "under-1000" | "1000-1400" | "1400-1800" | "1800-2200" | "2200-up";
export type ExplorerSpeed = "blitz" | "rapid";

/** The explorer's data on disk and its download. */
export interface ExplorerStatus {
  phase: "idle" | "checking" | "downloading" | "paused" | "verifying" | "failed";
  downloaded: number;
  total: number | null;
  error: string | null;
  installed: { month: string; games: number; bytes: number; note: string | null; newer: boolean; damaged: string | null } | null;
  /** What "Check for new data" found (this session only). */
  remote: { month: string; size: number; newer_data: boolean; needs_update: boolean } | null;
  checked_at: number | null;
  partial: number;
}

/** A move from a position: its White wins, draws and Black wins. */
export interface ExplorerRow {
  uci: string;
  san: string;
  white: number;
  draws: number;
  black: number;
}

export type ExplorerAnswer =
  | { state: "missing" | "newer" | "paused" }
  | { state: "damaged"; error: string }
  | { state: "few"; month: string }
  | { state: "moves"; month: string; total: number; fallback: boolean; moves: ExplorerRow[]; note: string | null };

export interface PuzzleProgress {
  step: number;
  due_at: number | null;
  retired: boolean;
  /** First attempt at a Lichess puzzle: your rating before and after. */
  rating: [number, number] | null;
}

/** Your puzzle rating (Glicko-2, from Lichess puzzles only). */
/** A theme behind the mistakes of your games: how often you allowed it (the
 *  opponent used it after your move) and missed it (the better move had it). */
export interface WeakTheme {
  theme: string;
  allowed: number;
  missed: number;
}

export interface RatingView {
  rating: number;
  deviation: number;
  /** Shown as "1500?" while uncertain. */
  provisional: boolean;
  from_lichess: boolean;
  games: number;
}

export interface NextLichess {
  kinds: string[];
  colors: string[];
  phases: string[];
  theme: string | null;
  /** -1 easier, 0 normal, 1 harder. */
  difficulty: number;
}

export interface PuzzleCheck {
  accepted: boolean;
  mate: boolean;
}

export interface FactLine {
  from_ply: number;
  san: string[];
  uci: string[];
  /** The move the fact is about: the capture, the promotion or the mate. */
  key: number;
  /** The move that sets up the motif, when it is not the key move. */
  motif: number | null;
}

export type Motif =
  | { kind: "hanging"; piece: PieceAt; by: PieceAt; defended: boolean; moved: boolean }
  | { kind: "fork"; by: PieceAt; targets: PieceAt[]; check: boolean }
  | { kind: "skewer"; by: PieceAt; front: PieceAt; behind: PieceAt }
  | { kind: "discoveredAttack"; moved: PieceAt; by: PieceAt; target: PieceAt; check: boolean }
  | { kind: "pin"; by: PieceAt; pinned: PieceAt; behind: PieceAt; absolute: boolean }
  | { kind: "removesDefender"; by: PieceAt; defender: PieceAt; target: PieceAt; lured: boolean }
  | { kind: "threat"; by: PieceAt; threat: string; targets: PieceAt[] }
  | { kind: "pinBreaks"; by: PieceAt; pinned: PieceAt; behind: PieceAt; target: PieceAt }
  | { kind: "trapped"; piece: PieceAt; by: PieceAt };

/** A structural difference after the line played, against the best line (luft-core
 *  `explain::Hint`), from the mover's side; `passedPawn` and `bishopPair` are the opponent's. */
export type Hint =
  | { kind: "doubledPawns"; file: string; isolated: boolean }
  | { kind: "isolatedPawn"; file: string }
  | { kind: "badBishop"; light: boolean }
  | { kind: "kingCover" }
  | { kind: "passedPawn"; file: string }
  | { kind: "bishopPair" }
  | { kind: "openFile"; file: string };

/** What one side wins along a line: the pieces taken (where) and the pieces given for them,
 *  equal trades cancelled. Adds up to the fact's amount. */
export interface Trade {
  won: PieceAt[];
  gave: PieceAt[];
}

/** One proven fact about a move (luft-core `explain::Fact`). Scores are from White's point of
 *  view; amounts are material on balance, in pawns; a mate has a line only when it is short
 *  and the line plays it out. The last group says why a good move (Brilliant, Great) works; their lines start with
 *  the move itself, an `onlyMove` line with the next best move instead. */
export type Fact =
  | { kind: "allowsMate"; moves: number; back_rank: boolean; line: FactLine | null }
  | { kind: "missedMate"; moves: number; back_rank: boolean; line: FactLine | null }
  | { kind: "allowsPromotion"; pawn: PieceAt; square: string; line: FactLine }
  | { kind: "missedPromotion"; pawn: PieceAt; square: string; line: FactLine }
  | { kind: "losesMaterial"; amount: number; trade: Trade | null; piece: PieceAt; motif: Motif | null; already: boolean; line: FactLine }
  | { kind: "missedMaterial"; amount: number; trade: Trade | null; piece: PieceAt; motif: Motif | null; line: FactLine }
  | { kind: "evalSwing"; best: LiveScore; played: LiveScore }
  | { kind: "mates"; moves: number; back_rank: boolean; line: FactLine | null }
  | { kind: "sacrifice"; piece: PieceAt; line: FactLine }
  | { kind: "takesBack"; piece: PieceAt; line: FactLine }
  | { kind: "winsMaterial"; amount: number; trade: Trade | null; piece: PieceAt; motif: Motif | null; back: boolean; line: FactLine }
  | { kind: "positional"; side: "white" | "black"; hints: Hint[] }
  | { kind: "draws"; how: "stalemate" | "material"; line: FactLine }
  | { kind: "promotes"; pawn: PieceAt; square: string; line: FactLine }
  | { kind: "onlyMove"; line: FactLine; reason: Fact | null; best: LiveScore; second: LiveScore };

/** What one move does (luft-core `explain::idea::Does`). */
export interface Does {
  uci: string;
  /** The knight or bishop it brings out from home. */
  develops: string | null;
  /** Its facts, the most specific first. */
  ideas: Idea[];
  /** Were it the mover's turn again, a move would mate. */
  threatensMate: boolean;
}

/** A move of a game: what it does, and after a mistake what the best move instead and the
 *  other side's best reply would do (`move_ideas`). */
export interface GameIdeas {
  ply: number;
  played: Does | null;
  best: Does | null;
  reply: Does | null;
}

/** What a coach said before a game is read (`coach_past`). */
export interface CoachPast {
  said: Record<number, string[]>;
  last: Record<string, number>;
}

export interface MoveFacts {
  ply: number;
  facts: Fact[];
}

export interface PositionEvent {
  game_id: number;
  /** Position after this many half-moves (0 = start). */
  ply: number;
  line: EngineLine | null;
}

export interface AnalysisStatus {
  state: "idle" | "running" | "puzzles" | "paused" | "no-engine" | "error" | "";
  game_id: number | null;
  done: number;
  total: number;
  queued: number;
  /** The user paused the background work. */
  held: boolean;
  error: string | null;
  /** Time left for the whole queue (analyses or puzzle search), from the measured speed. */
  remaining_s: number | null;
}
export type LiveEvent =
  | {
      kind: "lines";
      id: number;
      engine: string;
      depth: number;
      nodes: number;
      nps: number;
      /** Scores from the side to move's point of view. */
      lines: { multipv: number; score: LiveScore; pv: string[] }[];
      done: boolean;
    }
  | { kind: "stopped"; id: number }
  | { kind: "error"; id: number; message: string };

export interface ImportProgress {
  file: string;
  files_done: number;
  files_total: number;
  games: number;
}

export type Install = "linux" | "flatpak" | "windows";

export interface AppInfo {
  version: string;
  config_dir: string;
  data_dir: string;
  /** Where Stockfish comes from: the distribution, the Flatpak or the Windows installer. */
  install: Install;
  /** Logical CPUs (the backend's count; WebKit's navigator reports at most 8). */
  cores: number;
}

/** A newer release of Luft (Windows only): its version and its page on GitHub. */
export interface UpdateInfo {
  version: string;
  url: string;
}

export interface VerifiedAccount {
  platform: Platform;
  username: string;
  profile_url: string;
}

export type AccountErrorKind = "invalid-name" | "not-found" | "closed" | "rate-limited" | "network" | "unexpected";
export interface AccountError {
  kind: AccountErrorKind;
  detail?: string;
}

export interface EngineInfo {
  path: string;
  name: string;
  author: string | null;
  max_threads: number | null;
  max_hash_mb: number | null;
}

export type EngineErrorKind = "not-found" | "start" | "not-uci" | "timeout";
export interface EngineError {
  kind: EngineErrorKind;
  detail?: string;
}

export interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface DownloadEvent {
  platform: Platform;
  status: "started" | "finished" | "failed";
  file: string;
}

/** Whether the platform's page could be reached; if not, Play shows its own page instead. */
export interface ReachableEvent {
  platform: Platform;
  reachable: boolean;
}

export interface ExternalEvent {
  platform: Platform;
  host: string;
}

// ---------- Endgame practice ----------

export type EndgameGoal = "mate" | "win" | "draw";
export type EndgameTopic = "mates" | "pawns" | "rooks" | "queens" | "yours";
/** How a drill's goal was reached. */
export type EndgameReached = "mate" | "promoted" | "captured" | "dead_draw" | "held";
/** How an attempt ended: the goal reached, or too slow, the solution shown, or ended. */
export type EndgameReason = EndgameReached | "too_slow" | "shown" | "ended";
export type EndgameResult = "solved" | "mistake" | "hint" | "failed";
/** A result from one side's view. */
export type TbResult = "win" | "draw" | "loss";

/** How much of a set of tables is there. */
export interface TableSetState {
  files: number;
  present: number;
  bytes: number;
  missing_bytes: number;
}

/** The endgame tables: the basics pack, the full set with up to 5 pieces, your own folder,
 *  and a download's progress. */
export interface EndgameTablesStatus {
  phase: "idle" | "downloading" | "paused" | "failed";
  set: "pack" | "full" | null;
  files_done: number;
  files_total: number;
  bytes_done: number;
  bytes_total: number;
  pack: TableSetState;
  full: TableSetState;
  folder: string | null;
  folder_files: number;
  error: string | null;
}

export interface EndgameProgress {
  attempts: number;
  solved: number;
  last_result: EndgameResult | null;
  step: number;
  due_at: number | null;
  /** Fewest moves to the goal so far. */
  best_moves: number | null;
}

/** The game one of your positions comes from. */
export interface DrillGame {
  id: number;
  opponent: string;
  vs_computer: boolean;
  played_at: number;
  date_precision: string;
  /** Your move's half-move in the game, counting it. */
  ply: number;
  /** Your move there (SAN). */
  played: string;
  /** The result after it, from your side, when the tables still have it. */
  after: TbResult | null;
}

/** A drill with your progress: built in, or one of your positions (`game:<id>`). */
export interface DrillInfo {
  id: string;
  topic: EndgameTopic;
  goal: EndgameGoal;
  fen: string;
  user: Side;
  progress: EndgameProgress;
  /** The tables it needs are there. */
  ready: boolean;
  /** A new random position on every start (basic mates). */
  random: boolean;
  /** Your positions: the game and your move. */
  game: DrillGame | null;
}

/** The scan of your games for your positions. */
export interface EndgameScanStatus {
  phase: "idle" | "scanning" | "paused" | "failed";
  games_done: number;
  games_total: number;
  /** Positions this scan found that were not there before. */
  added: number;
  /** Your moves with up to 7 pieces the tables did not cover: up to 5 pieces, 6 or 7. */
  uncovered: { small: number; large: number };
  /** Requests to the Lichess tablebase in this scan. */
  requests: number;
  error: string | null;
  finished_at: number | null;
}

/** A drill as it starts: the tables' line in your moves (mate and win goals) and the limit. */
export interface DrillStart {
  fen: string;
  goal: EndgameGoal;
  user: Side;
  optimum: number | null;
  limit: number | null;
  /** Moves a draw is held for. */
  hold: number;
}

export interface EndgameStep {
  uci: string;
  san: string;
}

/** Your move judged by the tables, and the opponent's reply unless it changed the result. */
export interface EndgameMoveReply {
  played: EndgameStep;
  /** The move changed the result: it is taken back, with a move that keeps it. */
  mistake: { before: TbResult; after: TbResult; better: string | null } | null;
  reply: EndgameStep | null;
  reached: EndgameReached | null;
  /** After your move (a mistake) or after the reply. */
  fen: string;
}

export interface EndgameAttempt {
  drill: string;
  result: EndgameResult;
  reason: EndgameReason;
  moves: number;
  optimum: number | null;
  seconds: number | null;
}

// ---------- Openings: the library and your learned lines ----------

/** The first move an opening plays or answers: the library's headings. */
export type OpeningGroup = "e4" | "d4" | "flank" | "other";

/** A named line of moves from the start position (the Lichess chess-openings data). */
export interface OpeningLine {
  name: string;
  eco: string;
  san: string[];
  /** Standard UCI (castling as e1g1). */
  uci: string[];
  /** The side that chooses the line: who plays the last move of its shortest entry. */
  side: Side;
  /** The rule could not tell (a takeback, a forced move, a reply to check) and it is not
   *  decided yet: `side` is the opening's for now. */
  side_open: boolean;
  /** The answer to the last move for the side to move at the end, checked with Stockfish;
   *  appended when the line is learned as that side. */
  answer: { uci: string; san: string } | null;
}

/** A small board: an opening's position, or a variation's. */
export interface OpeningCard {
  /** A library id (`italian`) or a data family (`f:Grob Opening`). */
  id: string;
  name: string;
  /** The side that chooses the opening. */
  side: Side;
  group: OpeningGroup;
  in_library: boolean;
  fen: string;
  /** The move that led to the position (UCI). */
  last: string | null;
}

export interface VariationHit {
  card: OpeningCard;
  /** The variation's name without the opening's. */
  short: string;
  line: OpeningLine;
}

export interface LibrarySearch {
  openings: OpeningCard[];
  variations: VariationHit[];
  /** Variations found beyond those shown. */
  more: number;
}

/** Named variations of an opening, grouped by the name up to its first comma. */
export interface OpeningVariation {
  short: string;
  lines: OpeningLine[];
}

export interface Opening {
  id: string;
  name: string;
  side: Side;
  in_library: boolean;
  /** Our own short text; `null` for the data's families outside the library. */
  text: string | null;
  main: OpeningLine;
  variations: OpeningVariation[];
}

/** A line to put on your list. */
export interface NewLine {
  side: Side;
  moves: string[];
  name: string;
  eco: string;
  opening: string;
}

/** A line on your list and where its repetition stands. */
export interface LearnedLine extends NewLine {
  id: number;
  added_at: number;
  attempts: number;
  last_result: "solved" | "mistake" | "hint" | "failed" | null;
  step: number;
  due_at: number | null;
  /** The last run (ms since the epoch); `null` before the first. */
  last_at: number | null;
  /** The name of the opening it was learned from. */
  opening_name: string;
  /** It is that opening's main line. */
  main: boolean;
}

/** One run of a learned line in the drill. */
export interface LearnedAttempt {
  line_id: number;
  result: "solved" | "mistake" | "hint" | "failed";
  mistakes: number;
  hints: number;
  seconds: number | null;
  played_on: boolean;
}

/** One step of playing on against Stockfish after a line. */
export interface PlayOnStep {
  class: MoveClassId | null;
  accepted: boolean;
  /** Stockfish's move where yours was not accepted. */
  best: string | null;
  reply: string | null;
}

/** Why a game is drawn. */
export type DrawReason = "stalemate" | "repetition" | "material" | "fiftyMoves";

/** A step of playing on from a mistake in the review (`review_play_on`). */
export interface ReviewPlayStep {
  /** Your move, judged as the review rates a game's moves; null when none was given. */
  judged: {
    class: MoveClassId;
    /** From a Mistake on; an Inaccuracy goes on. */
    taken_back: boolean;
    loss: number;
    ep: number;
    /** What the move itself gets wrong; never what the better move would have done. */
    facts: Fact[];
    ideas: GameIdeas | null;
    /** Stockfish's line against a move taken back. */
    line: string[];
  } | null;
  /** The better move where yours was taken back. */
  best: string | null;
  /** The evaluation where the other side moves now, from your view, and your expected points. */
  score: { kind: "cp" | "mate"; value: number } | null;
  ep: number | null;
  /** Stockfish's move. */
  reply: string | null;
  /** The game is over: your points (1, 0.5 or 0) and, for a draw, why it is one. A move of yours
   *  that draws is not judged (`judged` null). */
  over: { points: number; draw: DrawReason | null } | null;
}

export const inApp = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Design checks in a plain browser: `npm run dev`, then open with `?mock`. */
const mock = !inApp && import.meta.env.DEV && typeof location !== "undefined" && new URLSearchParams(location.search).has("mock")
  ? await import("./mock")
  : null;

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!inApp) return mock ? (mock.mockCall(command, args) as T | null) : null;
  return invoke<T>(command, args);
}

async function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!inApp) return () => {};
  return listen<T>(event, (e) => handler(e.payload));
}

export const ipc = {
  settingsGet: () => call<Settings>("settings_get"),
  settingsSet: (settings: Settings) => call<Settings>("settings_set", { settings }),
  appInfo: () => call<AppInfo>("app_info"),
  /** A newer release, if there is one; asks GitHub at most once a day, only on Windows. */
  updateCheck: () => call<UpdateInfo | null>("update_check"),
  /** Opens the release page of `version` in the system browser. */
  updateOpen: (version: string) => call<void>("update_open", { version }),

  /** Rejects with an `AccountError`. */
  accountVerify: (platform: Platform, username: string) =>
    call<VerifiedAccount>("account_verify", { platform, username }),
  /** Identifies the engine at `path`, or searches for one (`null`). Rejects with an `EngineError`. */
  engineProbe: (path: string | null) => call<EngineInfo>("engine_probe", { path }),
  /** Native file chooser; `null` when cancelled or outside the app. `filter` limits it to
   *  some extensions (e.g. `.exe` for a program on Windows). */
  pickFile: async (title: string, filter?: { name: string; extensions: string[] }): Promise<string | null> => {
    if (!inApp) return null;
    const picked = await openDialog({ title, multiple: false, directory: false, filters: filter ? [filter] : undefined });
    return typeof picked === "string" ? picked : null;
  },

  /** Native folder chooser; `null` when cancelled or outside the app. */
  pickFolder: async (title: string): Promise<string | null> => {
    if (!inApp) return null;
    const picked = await openDialog({ title, multiple: false, directory: true });
    return typeof picked === "string" ? picked : null;
  },

  /** Native chooser for PGN files; `[]` when cancelled or outside the app. */
  pickPgnFiles: async (title: string, filterName: string): Promise<string[]> => {
    if (!inApp) return [];
    const picked = await openDialog({ title, multiple: true, directory: false, filters: [{ name: filterName, extensions: ["pgn", "PGN"] }] });
    if (!picked) return [];
    return Array.isArray(picked) ? picked : [picked];
  },

  /** Puts text into the system clipboard through Tauri (the WebView's own clipboard API did not
   *  reach the system clipboard on GNOME/Wayland). Rejects on failure. */
  /** Writes to Luft's log that a sound could not be played. */
  soundFailed: (message: string) => call<void>("sound_failed", { message }),
  copyText: async (text: string): Promise<void> => {
    if (inApp) return writeText(text);
    await navigator.clipboard.writeText(text);
  },

  gamesList: (filter: GameFilter, after: Cursor | null, limit: number) =>
    call<GamePage>("games_list", { filter, after, limit }),
  gamesSummary: (filter: GameFilter) => call<Summary>("games_summary", { filter }),
  /** What the game list's filters offer (the sources and time classes there are games for). */
  gamesOptions: () => call<FilterOptions>("games_options"),
  gamesRatingLines: (filter: GameFilter) => call<RatingLine[]>("games_rating_lines", { filter }),
  gameDetail: (id: number) => call<GameDetail | null>("game_detail", { id }),
  /** Loads the game in its platform's play view; resolves to that platform. */
  gameOpen: (id: number) => call<Platform>("game_open", { id }),
  syncStart: (onlyStale: boolean) => call<boolean>("sync_start", { onlyStale }),
  syncCancel: () => call<void>("sync_cancel"),
  syncStatus: () => call<SyncStatus>("sync_status"),
  pgnInspect: (paths: string[]) => call<Inspection>("pgn_inspect", { paths }),
  pgnImport: (paths: string[], myName: string | null, remember: boolean) =>
    call<ImportReport>("pgn_import", { paths, myName, remember }),

  /** Live engine of the analysis board; `fen` null = standard start position. */
  liveAnalyse: (id: number, fen: string | null, moves: string[], multipv: number, chess960: boolean) =>
    call<void>("live_analyse", { id, fen, moves, multipv, chess960 }),
  liveStop: () => call<void>("live_stop"),
  gameReview: (id: number) => call<StoredReview | null>("game_review", { id }),
  /** Facts about every inaccuracy, mistake, miss and blunder of a game (computed on demand). */
  explainMoves: (id: number) => call<MoveFacts[]>("explain_moves", { id }),
  moveIdeas: (id: number) => call<GameIdeas[]>("move_ideas", { id }),
  /** What a coach said before: in this game (line ids by ply), and when last in the others. */
  coachPast: (id: number, coach: "burl" | "mila") => call<CoachPast>("coach_past", { id, coach }),
  /** Keeps which of its lines a coach says at which move of a game. */
  coachRemember: (id: number, coach: "burl" | "mila", said: Record<number, string[]>) => call<null>("coach_remember", { id, coach, said }),
  /** The engine's better line instead of the move at `ply` (UCI, up to eight half-moves). */
  betterLine: (gameId: number, ply: number) => call<string[]>("better_line", { gameId, ply }),
  /** Classifies a move tried instead of the mistake at `ply`. */
  puzzlesList: (source: "game" | "lichess") => call<PuzzleItem[]>("puzzles_list", { source }),
  /** `step`: the solver move (0 = first). */
  puzzleCheck: (id: number, step: number, uci: string) => call<PuzzleCheck>("puzzle_check", { id, step, uci }),
  puzzleRating: () => call<RatingView>("puzzle_rating"),
  /** A new Lichess puzzle near your rating; `null` when none passes the filters. */
  puzzleNextLichess: (pick: NextLichess) => call<PuzzleItem | null>("puzzle_next_lichess", { pick }),
  lichessThemes: () => call<string[]>("lichess_themes"),
  puzzleWeakThemes: () => call<WeakTheme[]>("puzzle_weak_themes"),
  puzzleRunInfo: (mode: RunMode) => call<RunInfo>("puzzle_run_info", { mode }),
  puzzleRunPuzzles: (mode: RunMode, from: number, exclude: string[]) => call<PuzzleItem[]>("puzzle_run_puzzles", { mode, from, exclude }),
  puzzleRunFinish: (run: RunRecord) => call<RunSaved>("puzzle_run_finish", { run }),
  puzzleSetInfo: (theme: string) => call<SetInfo>("puzzle_set_info", { theme }),
  puzzleSetFinish: (run: RunRecord) => call<RunSaved>("puzzle_set_finish", { run }),
  insightsReport: (filter: GameFilter) => call<InsightsPayload>("insights_report", { filter }),
  insightsAnalyze: (filter: GameFilter) => call<number>("insights_analyze", { filter }),
  insightsUpdate: (filter: GameFilter) => call<number>("insights_update", { filter }),
  /** Opens a Lichess puzzle's game in the system browser. */
  puzzleOpenSource: (id: number) => call<void>("puzzle_open_source", { id }),
  puzzleAttempt: (id: number, result: "solved" | "mistake" | "hint" | "failed", seconds: number | null) => call<PuzzleProgress>("puzzle_attempt", { id, result, seconds }),
  analysisStatus: () => call<AnalysisStatus>("analysis_status"),
  /** The game open in the review is analysed next; `null` when it closes. */
  analysisPrefer: (id: number | null) => call<void>("analysis_prefer", { id }),
  analysisHold: (held: boolean) => call<void>("analysis_hold", { held }),
  analysisStop: () => call<void>("analysis_stop"),
  onAnalysisStatus: (handler: (s: AnalysisStatus) => void) => on<AnalysisStatus>("analysis-status", handler),
  onAnalysisDone: (handler: (gameId: number) => void) => on<number>("analysis-done", handler),
  onLive: (handler: (e: LiveEvent) => void) => on<LiveEvent>("live-engine", handler),
  /** The best line of each position of the game being analyzed, as soon as it is known. */
  onAnalysisPosition: (handler: (e: PositionEvent) => void) => on<PositionEvent>("analysis-position", handler),

  onSyncStatus: (handler: (s: SyncStatus) => void) => on<SyncStatus>("sync-status", handler),
  lichessDbStatus: () => call<LichessDbStatus>("lichess_db_status"),
  lichessDbDownload: () => call<void>("lichess_db_download"),
  lichessDbStop: () => call<void>("lichess_db_stop"),
  lichessDbRemove: () => call<void>("lichess_db_remove"),
  /** `force`: now; else only when the last check is 30 days old. Never downloads. */
  lichessDbCheck: (force: boolean) => call<void>("lichess_db_check", { force }),
  onLichessDbStatus: (handler: (s: LichessDbStatus) => void) => on<LichessDbStatus>("lichess-db-status", handler),
  explorerStatus: () => call<ExplorerStatus>("explorer_status"),
  /** Asks for the newest data's description; never downloads. Only on request. */
  explorerCheck: () => call<void>("explorer_check"),
  explorerDownload: () => call<void>("explorer_download"),
  explorerStop: () => call<void>("explorer_stop"),
  explorerRemove: () => call<void>("explorer_remove"),
  onExplorerStatus: (handler: (s: ExplorerStatus) => void) => on<ExplorerStatus>("explorer-status", handler),
  /** The moves played from a position; all ratings where the band has too few games. */
  explorerLookup: (fen: string, speed: ExplorerSpeed, band: ExplorerBand) => call<ExplorerAnswer>("explorer_lookup", { fen, speed, band }),
  endgameTablesStatus: () => call<EndgameTablesStatus>("endgame_tables_status"),
  /** `pack`: the tables the built-in drills need; `full`: every table with up to 5 pieces. */
  endgameTablesDownload: (set: "pack" | "full") => call<void>("endgame_tables_download", { set }),
  endgameTablesStop: () => call<void>("endgame_tables_stop"),
  onEndgameTablesStatus: (handler: (s: EndgameTablesStatus) => void) => on<EndgameTablesStatus>("endgame-tables-status", handler),
  endgameDrills: () => call<DrillInfo[]>("endgame_drills"),
  endgameStart: (drill: string) => call<DrillStart>("endgame_start", { drill }),
  /** `userMoves` counts this move. */
  /** `promotion`: the piece picked ("q", "r", "b", "n"); `null` for other moves. */
  endgameMove: (fen: string, from: string, to: string, promotion: string | null, goal: EndgameGoal, userMoves: number, seed: number) =>
    call<EndgameMoveReply>("endgame_move", { fen, from, to, promotion, goal, userMoves, seed }),
  /** The tables' move for the side to move (UCI). */
  endgameHint: (fen: string) => call<string | null>("endgame_hint", { fen }),
  /** The tables' line from here to the goal (UCI). */
  endgameSolution: (fen: string, goal: EndgameGoal) => call<string[]>("endgame_solution", { fen, goal }),
  endgameFinish: (attempt: EndgameAttempt) => call<EndgameProgress>("endgame_finish", { attempt }),
  /** Scans your games for your positions in the background (skipped when nothing changed). */
  endgameScan: () => call<void>("endgame_scan"),
  endgameScanStatus: () => call<EndgameScanStatus>("endgame_scan_status"),
  onEndgameScanStatus: (handler: (s: EndgameScanStatus) => void) => on<EndgameScanStatus>("endgame-scan-status", handler),
  libraryCards: () => call<OpeningCard[]>("library_cards"),
  librarySearch: (query: string, side: Side) => call<LibrarySearch>("library_search", { query, side }),
  libraryOpening: (id: string) => call<Opening>("library_opening", { id }),
  /** A library opening's lesson: the line, the side it is learned as, what each move does. */
  openingLesson: (id: string) => call<Lesson>("opening_lesson", { id }),
  learnedLines: () => call<LearnedLine[]>("learned_lines"),
  /** Learn this: the line goes on your list, due now; the same line again keeps its progress. */
  learnLine: (line: NewLine) => call<LearnedLine>("learn_line", { line }),
  unlearnLine: (id: number) => call<void>("unlearn_line", { id }),
  learnedFinish: (attempt: LearnedAttempt) => call<LearnedLine>("learned_finish", { attempt }),
  /** With `uci` your move is judged first; with `reply` Stockfish answers. */
  openingPlayOn: (moves: string[], uci: string | null, reply: boolean, seed: number) =>
    call<PlayOnStep>("opening_play_on", { moves, uci, reply, seed }),
  /** Playing on from your mistake at `ply` of a finished game: `moves` were played instead so far,
   *  the better move first. With `uci` your next move is judged, then Stockfish answers. */
  reviewPlayOn: (id: number, ply: number, moves: string[], uci: string | null, seed: number) =>
    call<ReviewPlayStep>("review_play_on", { id, ply, moves, uci, seed }),
  /** Stockfish's best move where you are to move, searched while you think. */
  reviewPlayOnLook: (id: number, ply: number, moves: string[]) => call<string | null>("review_play_on_look", { id, ply, moves }),
  reviewPlayOnStop: () => call<void>("review_play_on_stop"),
  onGamesChanged: (handler: () => void) => on<null>("games-changed", () => handler()),
  onImportProgress: (handler: (p: ImportProgress) => void) => on<ImportProgress>("import-progress", handler),
  /** Files dragged over / dropped on our UI WebView. */
  onDragDrop: async (handler: (e: { type: "enter" | "over" | "drop" | "leave"; paths: string[] }) => void): Promise<UnlistenFn> => {
    if (!inApp) return () => {};
    return getCurrentWebview().onDragDropEvent((event) => {
      const p = event.payload;
      handler({ type: p.type, paths: "paths" in p ? p.paths : [] });
    });
  },

  playShow: (platform: Platform | null) => call<void>("play_show", { platform }),
  playSetBounds: (bounds: Bounds) => call<void>("play_set_bounds", { bounds }),
  playBack: () => call<void>("play_back"),
  playReload: () => call<void>("play_reload"),
  playHome: () => call<void>("play_home"),
  playFullscreen: (on: boolean) => call<void>("play_fullscreen", { on }),
  /** The keyboard back to the page after a click on the play bar. */
  playFocus: () => call<void>("play_focus"),

  onDownload: (handler: (e: DownloadEvent) => void) => on<DownloadEvent>("play-download", handler),
  onReachable: (handler: (e: ReachableEvent) => void) => on<ReachableEvent>("play-reachable", handler),
  onExternal: (handler: (e: ExternalEvent) => void) => on<ExternalEvent>("play-external", handler),
  /** Play's keys, caught natively before the page sees them (src-tauri/src/shortcuts.rs). */
  onShortcut: (handler: (s: Shortcut) => void) => on<Shortcut>("shortcut", handler),
  /** The window entered or left full screen (also through the window manager). */
  onWindowFullscreen: (handler: (on: boolean) => void) => on<boolean>("window-fullscreen", handler),
};
