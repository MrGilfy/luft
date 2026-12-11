// Insights screen: filters (remembered), the open tab, the report from the Rust side and
// the way from a number to its games. Sample-size rules: under 5
// games only the counts, 5 to 9 faded and marked "few games", from 10 normal with the 95 % range.

import { app } from "./app.svelte";
import { games } from "./games.svelte";
import { ipc, type GameFilter, type InsightsPayload, type Side, type Source, type TimeClass } from "./ipc";

export type Tab = "overview" | "accuracy" | "results" | "openings" | "time" | "motifs";
export const TABS: Tab[] = ["overview", "accuracy", "results", "openings", "time", "motifs"];

export type Period = "3m" | "12m" | "all";

export interface InsightFilters {
  source: Source | "all";
  time: TimeClass | "all";
  color: Side | "both";
  period: Period;
  /** Games against computers are left out unless this is on. */
  computers: boolean;
}

const DEFAULTS: InsightFilters = { source: "all", time: "all", color: "both", period: "all", computers: false };
const FILTER_KEY = "luft.insights.filters";
const TAB_KEY = "luft.insights.tab";
const DAY = 86_400_000;

export type Sample = "counts" | "few" | "ok";

/** How a number from `n` games may be shown. */
export function sample(n: number): Sample {
  return n < 5 ? "counts" : n < 10 ? "few" : "ok";
}

export function toFilter(f: InsightFilters, now = Date.now()): GameFilter {
  return {
    sources: f.source === "all" ? [] : [f.source],
    time_classes: f.time === "all" ? [] : [f.time],
    outcomes: [],
    colors: f.color === "both" ? [] : [f.color],
    rated: [],
    from: f.period === "3m" ? now - 91 * DAY : f.period === "12m" ? now - 365 * DAY : null,
    to: null,
    query: null,
    computers: f.computers ? null : false,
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
  filters = $state<InsightFilters>(load(FILTER_KEY, DEFAULTS));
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

  /** The Accuracy chart's view and the Time tab's time control (base+increment), per session. */
  accuracyView = $state<"game" | "opening" | "middlegame" | "endgame">("game");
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
