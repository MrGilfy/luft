// Insights screen: filters (remembered), the open tab, the report from the Rust side and
// the way from a number to its games. Sample-size rules: under 5
// games only the counts, 5 to 9 faded and marked "few games", from 10 normal with the 95 % range.

import { loadPool, savePool } from "./ratingPool";
import { app } from "./app.svelte";
import { games } from "./games.svelte";
import { timeClassesOf, type TimeGroup } from "./games.svelte";
import { ipc, type AnalysisStatus, type GameFilter, type InsightsPayload, type OutdatedGames, type Side, type Source } from "./ipc";
import { migratePeriod, periodRange, type Period } from "./period";

export type Tab = "overview" | "accuracy" | "results" | "openings" | "time" | "motifs";
export const TABS: Tab[] = ["overview", "accuracy", "results", "openings", "time", "motifs"];

export type { Period };

export interface InsightFilters {
  /** Empty lists mean All. */
  sources: Source[];
  times: TimeGroup[];
  colors: Side[];
  period: Period;
  /** Custom range, `YYYY-MM-DD` (local). */
  from: string;
  to: string;
  /** All games, only against people (the default) or only against computers. */
  opponents: Opponents;
}

export type Opponents = "all" | "people" | "computers";

const DEFAULTS: InsightFilters = { sources: [], times: [], colors: [], period: "all", from: "", to: "", opponents: "people" };
const FILTER_KEY = "luft.insights.filters";
const TAB_KEY = "luft.insights.tab";

/** Filters as stored: lists now; one value each before (source "all", time "all", color
 *  "both", period "3m"/"12m"/"all", computers on or off), taken over. */
export function readFilters(saved: Record<string, unknown> | null): InsightFilters {
  if (!saved) return structuredClone(DEFAULTS);
  const list = <T>(key: string, old: string, none: string): T[] => {
    if (Array.isArray(saved[key])) return saved[key] as T[];
    const v = saved[old];
    return typeof v === "string" && v !== none ? [v as T] : [];
  };
  const times = list<string>("times", "time", "all").map((t) => (t === "ultrabullet" ? "bullet" : t)) as TimeGroup[];
  return {
    sources: list<Source>("sources", "source", "all"),
    times: [...new Set(times)],
    colors: list<Side>("colors", "color", "both"),
    period: migratePeriod(saved.period),
    from: typeof saved.from === "string" ? saved.from : "",
    to: typeof saved.to === "string" ? saved.to : "",
    // Before: `computers` on kept games against computers in.
    opponents: ["all", "people", "computers"].includes(saved.opponents as string) ? (saved.opponents as Opponents) : saved.computers === true ? "all" : "people",
  };
}

export type Sample = "counts" | "few" | "ok";

/** How a number from `n` games may be shown. */
export function sample(n: number): Sample {
  return n < 5 ? "counts" : n < 10 ? "few" : "ok";
}

/** What the line about earlier ratings offers: nothing to say (`none`), only the numbers without
 *  an engine (`plain`), the button while some games are not asked for yet or the background was
 *  stopped (`ask`), else whether the update runs or is paused. */
export function updateState(o: OutdatedGames, s: AnalysisStatus, noEngine: boolean): "none" | "plain" | "ask" | "held" | "running" {
  if (o.games === 0) return "none";
  if (noEngine) return "plain";
  const stopped = s.state === "idle" && s.queued === 0;
  if (o.waiting < o.games || stopped) return "ask";
  return s.held ? "held" : "running";
}

export function toFilter(f: InsightFilters, now = Date.now()): GameFilter {
  const { from, to } = periodRange(f.period, f.from, f.to, now);
  return {
    sources: f.sources,
    time_classes: timeClassesOf(f.times),
    outcomes: [],
    colors: f.colors,
    rated: [],
    from,
    to,
    query: null,
    computers: f.opponents === "all" ? null : f.opponents === "computers",
  };
}

function load<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (raw) return typeof fallback === "object" ? { ...fallback, ...JSON.parse(raw) } : (JSON.parse(raw) as T);
  } catch {
    // Storage unavailable or broken: the defaults.
  }
  return structuredClone(fallback);
}

function loadRaw(key: string): Record<string, unknown> | null {
  try {
    const raw = localStorage.getItem(key);
    if (raw) return JSON.parse(raw) as Record<string, unknown>;
  } catch {
    // Storage unavailable or broken: the defaults.
  }
  return null;
}

function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Remembering is a convenience only.
  }
}

/** Design checks in a plain browser may open a tab directly: `?screen=insights&tab=results`. */
function startTab(): Tab {
  if (import.meta.env.DEV && typeof location !== "undefined") {
    const wanted = new URLSearchParams(location.search).get("tab") as Tab | null;
    if (wanted && TABS.includes(wanted)) return wanted;
  }
  const saved = load<string>(TAB_KEY, "overview") as Tab;
  return TABS.includes(saved) ? saved : "overview";
}

class InsightsStore {
  filters = $state<InsightFilters>(readFilters(loadRaw(FILTER_KEY)));
  tab = $state<Tab>(startTab());
  data = $state<InsightsPayload | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  /** Games just sent to the analysis by "Analyze the rest". */
  requested = $state<number | null>(null);
  /** Openings expanded in the tables (`white:Italian Game`, `black:other`). */
  open = $state<string[]>([]);

  private generation = 0;
  private started = false;
  private timer: ReturnType<typeof setTimeout> | null = null;

  /** Subscribes to new games and analyses once and loads the report. */
  start() {
    if (!this.started) {
      this.started = true;
      void ipc.onGamesChanged(() => this.reloadSoon());
    }
    void this.reload();
  }

  setFilters(change: (f: InsightFilters) => void) {
    const next = $state.snapshot(this.filters) as InsightFilters;
    change(next);
    this.filters = next;
    save(FILTER_KEY, next);
    void this.reload();
  }

  setTab(tab: Tab) {
    this.tab = tab;
    save(TAB_KEY, tab);
  }

  toggleOpen(key: string) {
    this.open = this.open.includes(key) ? this.open.filter((k) => k !== key) : [...this.open, key];
  }

  async reload() {
    const generation = ++this.generation;
    this.loading = true;
    try {
      const data = await ipc.insightsReport(toFilter(this.filters));
      if (generation !== this.generation) return;
      this.data = data;
      this.error = null;
    } catch (e) {
      if (generation === this.generation) this.error = String(e);
    } finally {
      if (generation === this.generation) this.loading = false;
    }
  }

  /** Analyses finish one by one: refresh at most every few seconds. */
  reloadSoon() {
    if (this.timer) return;
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.reload();
    }, 3000);
  }

  async analyzeRest() {
    this.requested = (await ipc.insightsAnalyze(toFilter(this.filters))) ?? 0;
    void this.reload();
  }

  /** "Update all": the games with an earlier rating, in the background. */
  async updateAll() {
    this.requested = null;
    await ipc.insightsUpdate(toFilter(this.filters));
    void this.reload();
  }

  /** The Accuracy chart's view and the Time tab's time control (base+increment), per session. */
  accuracyView = $state<"game" | "opening" | "middlegame" | "endgame">("game");
  /** The rating tile's pool picked (remembered across restarts) (`source|time_class`); null: the one played most lately. */
  ratingPool = $state<string | null>(loadPool("luft.insights.ratingPool"));
  setRatingPool(pool: string) {
    this.ratingPool = pool;
    savePool("luft.insights.ratingPool", pool);
  }
  control = $state<string | null>(null);

  /** Opens the games behind a number in the game list. */
  show(label: string, ids: number[]) {
    if (ids.length === 0) return;
    games.select({ label, ids });
    app.closeReview();
    app.go("review");
  }

  /** Opens the games of these moves; each row opens the review at its (first) move. */
  showMoves(label: string, moves: { game: number; ply: number }[]) {
    if (moves.length === 0) return;
    const plies: Record<number, number> = {};
    for (const mv of moves) if (!(mv.game in plies)) plies[mv.game] = mv.ply;
    games.select({ label, ids: Object.keys(plies).map(Number), plies, moves: moves.length });
    app.closeReview();
    app.go("review");
  }
}

export const insights = new InsightsStore();
