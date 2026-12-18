// State of the game list: filters (remembered), loaded pages, selection, sync status and
// the PGN import flow. Data comes from the Rust side; nothing is stored here for good.

import { loadPool, savePool } from "./ratingPool";
import { fmt, m } from "./i18n";
import {
  ipc,
  type Cursor,
  type FilterOptions,
  type GameFilter,
  type GameRow,
  type RatingLine,
  type ImportProgress,
  type ImportReport,
  type Inspection,
  type Outcome,
  type Side,
  type Source,
  type Summary,
  type SyncStatus,
  type TimeClass,
} from "./ipc";
import { migratePeriod, periodRange, type Period } from "./period";

/** Time filter buttons; Bullet includes Ultrabullet. */
export type TimeGroup = "bullet" | "blitz" | "rapid" | "classical" | "daily";
const TIME_GROUPS: Record<TimeGroup, TimeClass[]> = {
  bullet: ["ultrabullet", "bullet"],
  blitz: ["blitz"],
  rapid: ["rapid"],
  classical: ["classical"],
  daily: ["daily"],
};

export type { Period };
export type Mode = "rated" | "casual";

export interface Filters {
  sources: Source[];
  times: TimeGroup[];
  outcomes: Outcome[];
  colors: Side[];
  modes: Mode[];
  period: Period;
  /** Custom range, `YYYY-MM-DD` (local). */
  from: string;
  to: string;
  query: string;
}

const EMPTY: Filters = { sources: [], times: [], outcomes: [], colors: [], modes: [], period: "all", from: "", to: "", query: "" };
const STORAGE_KEY = "luft.games.filters";
const PAGE = 100;

function loadFilters(): Filters {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const saved = { ...EMPTY, ...JSON.parse(raw) } as Filters;
      return { ...saved, period: migratePeriod(saved.period) };
    }
  } catch {
    // Storage unavailable or broken: start without filters.
  }
  return structuredClone(EMPTY);
}

export function toQuery(f: Filters, now = Date.now()): GameFilter {
  const { from, to } = periodRange(f.period, f.from, f.to, now);
  return {
    sources: f.sources,
    time_classes: f.times.flatMap((t) => TIME_GROUPS[t]),
    outcomes: f.outcomes,
    colors: f.colors,
    rated: f.modes.map((mode) => mode === "rated"),
    from,
    to,
    query: f.query.trim() || null,
  };
}

/** The time classes behind some time groups. */
export function timeClassesOf(groups: TimeGroup[]): TimeClass[] {
  return groups.flatMap((g) => TIME_GROUPS[g]);
}

/** The time filter's groups that there are games for (Bullet stands for Ultrabullet too). */
export function timeGroupsOf(classes: TimeClass[]): TimeGroup[] {
  return (Object.keys(TIME_GROUPS) as TimeGroup[]).filter((g) => TIME_GROUPS[g].some((c) => classes.includes(c)));
}

/** Filters set behind the "Filters" button, the period among them (search is not counted). */
export function activeCount(f: Filters): number {
  return [f.sources, f.times, f.outcomes, f.colors, f.modes].filter((l) => l.length > 0).length + (f.period !== "all" ? 1 : 0);
}

/** "a", "a and b", "a, b and c". */
export function andList(items: string[]): string {
  if (items.length < 2) return items.join("");
  return fmt(m.games.say.and, { a: items.slice(0, -1).join(", "), b: items[items.length - 1] });
}

/** A short local date: "1 Nov 2026". */
function dayText(value: string): string {
  const [y, mo, d] = value.split("-").map(Number);
  return y && mo && d ? new Date(y, mo - 1, d).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" }) : "";
}

/** What the filters keep, as a sentence: "Blitz and rapid games, won, as Black, on Lichess,
 *  last 30 days." */
export function filterSentence(f: Filters): string {
  const say = m.games.say;
  const times = f.times.map((t) => m.games.timeClasses[t].toLowerCase());
  let s = times.length ? fmt(say.times, { list: andList(times) }) : say.all;
  s = s.charAt(0).toUpperCase() + s.slice(1);
  if (f.outcomes.length) s += fmt(say.outcomes, { list: andList(f.outcomes.map((o) => m.games.outcomes[o].toLowerCase())) });
  if (f.colors.length === 1) s += fmt(say.side, { side: m.games.sides[f.colors[0]] });
  if (f.sources.length) s += " " + fmt(say.sources, { list: andList(f.sources.map((x) => m.games.sources[x])) });
  if (f.modes.length === 1) s += f.modes[0] === "rated" ? say.rated : say.casual;
  if (f.period === "custom") {
    const from = dayText(f.from);
    const to = dayText(f.to);
    if (from && to) s += fmt(say.range, { from, to });
    else if (from) s += fmt(say.since, { from });
    else if (to) s += fmt(say.until, { to });
  } else if (f.period !== "all") {
    s += fmt(say.last, { period: m.choice.periods[f.period] });
  }
  return s + ".";
}

export function isFiltered(f: Filters): boolean {
  return (
    f.sources.length + f.times.length + f.outcomes.length + f.colors.length + f.modes.length > 0 ||
    f.period !== "all" ||
    f.query.trim() !== ""
  );
}

export type ImportState =
  | { step: "idle" }
  | { step: "inspecting" }
  | { step: "asking"; paths: string[]; inspection: Inspection }
  | { step: "importing"; progress: ImportProgress | null }
  | { step: "done"; report: ImportReport }
  | { step: "failed"; message: string };

/** A set of games chosen in Insights, shown instead of the filters until it is cleared. */
export interface Selection {
  label: string;
  ids: number[];
  /** A move per game to open the review at (a selection of moves). */
  plies?: Record<number, number>;
  /** How many moves the selection stands for, if it is one of moves. */
  moves?: number;
}

class GamesStore {
  filters = $state<Filters>(loadFilters());
  selection = $state<Selection | null>(null);
  rows = $state<GameRow[]>([]);
  /** The rating line's pools within the platform and time filters, played most lately first. */
  ratingLines = $state<RatingLine[]>([]);
  /** The pool picked for the rating line this session (`source|time_class`); null: the preset. */
  ratingPool = $state<string | null>(loadPool("luft.games.ratingPool"));
  setRatingPool(pool: string) {
    this.ratingPool = pool;
    savePool("luft.games.ratingPool", pool);
  }
  next = $state<Cursor | null>(null);
  summary = $state<Summary | null>(null);
  /** What the filters offer: the sources and time classes there are games for. */
  options = $state<FilterOptions | null>(null);
  /** All stored games, ignoring filters (decides the empty state). */
  total = $state<number | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  /** Keyboard selection in the list (Enter opens the review). */
  selectedId = $state<number | null>(null);
  sync = $state<SyncStatus>({ running: false, accounts: [] });
  imports = $state<ImportState>({ step: "idle" });
  /** Files currently dragged over the window (count of .pgn and other files). */
  dragging = $state<{ pgn: number; other: number } | null>(null);

  private generation = 0;
  private started = false;
  private refreshTimer: ReturnType<typeof setTimeout> | null = null;

  /** Subscribes to backend events once and loads the first page. */
  async start() {
    if (this.started) return;
    this.started = true;
    void ipc.onSyncStatus((s) => (this.sync = s));
    void ipc.onGamesChanged(() => this.refreshSoon());
    void ipc.onImportProgress((p) => {
      if (this.imports.step === "importing") this.imports = { step: "importing", progress: p };
    });
    const status = await ipc.syncStatus();
    if (status) this.sync = status;
    await this.reload();
  }

  setFilters(change: (f: Filters) => void) {
    const next = $state.snapshot(this.filters) as Filters;
    change(next);
    this.filters = next;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Remembering filters is a convenience only.
    }
    void this.reload();
  }

  resetFilters() {
    this.setFilters((f) => Object.assign(f, structuredClone(EMPTY)));
  }

  /** Loads the first page again (keeps as many rows as were loaded, so the view stays put). */
  async reload() {
    const generation = ++this.generation;
    const query = this.query();
    const limit = Math.max(PAGE, Math.min(this.rows.length, 1000));
    this.loading = true;
    try {
      const [page, summary, all, options, lines] = await Promise.all([
        ipc.gamesList(query, null, limit),
        ipc.gamesSummary(query),
        ipc.gamesSummary(toQuery(EMPTY)),
        ipc.gamesOptions(),
        ipc.gamesRatingLines(query),
      ]);
      if (generation !== this.generation) return;
      this.ratingLines = lines ?? [];
      this.rows = page?.rows ?? [];
      this.next = page?.next ?? null;
      this.summary = summary;
      this.total = all?.total ?? 0;
      if (options) this.options = options;
      this.error = null;
      if (!this.rows.some((r) => r.id === this.selectedId)) this.selectedId = null;
    } catch (e) {
      if (generation === this.generation) this.error = String(e);
    } finally {
      if (generation === this.generation) this.loading = false;
    }
  }

  async loadMore() {
    if (!this.next || this.loading) return;
    const generation = this.generation;
    this.loading = true;
    try {
      const page = await ipc.gamesList(this.query(), this.next, PAGE);
      if (generation !== this.generation || !page) return;
      this.rows = [...this.rows, ...page.rows];
      this.next = page.next;
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  /** The list's query: the selection alone while there is one, else the filters. */
  query(): GameFilter {
    return this.selection ? { ...toQuery(EMPTY), ids: this.selection.ids } : toQuery(this.filters);
  }

  /** Shows a selection from Insights (the filters stay as they were for later). */
  select(selection: Selection) {
    this.selection = selection;
    this.selectedId = null;
    this.rows = [];
    void this.reload();
  }

  clearSelection() {
    this.selection = null;
    this.rows = [];
    void this.reload();
  }

  /** New games arrive in batches during a sync; refresh at most once a second. */
  refreshSoon() {
    if (this.refreshTimer) return;
    this.refreshTimer = setTimeout(() => {
      this.refreshTimer = null;
      void this.reload();
    }, 1000);
  }

  /** Moves the selection by `delta` rows (keyboard). */
  move(delta: number) {
    if (this.rows.length === 0) return;
    const index = this.rows.findIndex((r) => r.id === this.selectedId);
    const next = index < 0 ? 0 : Math.min(Math.max(index + delta, 0), this.rows.length - 1);
    this.selectedId = this.rows[next].id;
    if (next >= this.rows.length - 5) void this.loadMore();
  }

  syncNow() {
    void ipc.syncStart(false);
  }

  cancelSync() {
    void ipc.syncCancel();
  }

  // ---------- PGN import ----------

  async pickAndImport() {
    const paths = await ipc.pickPgnFiles(m.pgn.pickTitle, m.pgn.filterName);
    if (paths.length > 0) await this.beginImport(paths);
  }

  /** Checks the files; asks for the user's name only when no known name plays. */
  async beginImport(paths: string[]) {
    if (this.imports.step === "inspecting" || this.imports.step === "importing") return;
    this.imports = { step: "inspecting" };
    try {
      const inspection = await ipc.pgnInspect(paths);
      if (!inspection) {
        this.imports = { step: "idle" };
        return;
      }
      if (inspection.games === 0) {
        const problems = inspection.files
          .filter((f) => f.error)
          .map((f) => ({ file: f.name, game: 0, reason: f.error ?? "" }));
        this.imports = { step: "done", report: { files: inspection.files.length, added: 0, duplicate: 0, skipped: 0, problems } };
        return;
      }
      if (inspection.matched < inspection.games && inspection.names.length > 0) {
        this.imports = { step: "asking", paths, inspection };
        return;
      }
      await this.runImport(paths, null, false);
    } catch (e) {
      this.imports = { step: "failed", message: fmt(m.pgn.failed, { error: String(e) }) };
    }
  }

  async runImport(paths: string[], myName: string | null, remember: boolean) {
    this.imports = { step: "importing", progress: null };
    try {
      const report = await ipc.pgnImport(paths, myName, remember);
      this.imports = report ? { step: "done", report } : { step: "idle" };
    } catch (e) {
      this.imports = { step: "failed", message: fmt(m.pgn.failed, { error: String(e) }) };
    }
    await this.reload();
  }

  cancelImport() {
    this.imports = { step: "idle" };
  }
}

export const games = new GamesStore();
