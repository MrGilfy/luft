// Shared wording of the Insights tabs.
import { timeControl } from "../../lib/format";
import { fmt, m } from "../../lib/i18n";
import type { RatingPool } from "../../lib/ipc";
import { themeName } from "../../lib/puzzles.svelte";

export const pct = (x: number) => `${Math.round(x * 100)}%`;
export const acc1 = (x: number) => (Math.round(x * 10) / 10).toFixed(1);

/** "chess.com Rapid"; in a tooltip or a selection's label "chess.com, Rapid". */
export function poolName(pool: Pick<RatingPool, "source" | "time_class">, separator = ", "): string {
  const site = m.games.sourceShort[pool.source];
  return pool.time_class ? `${site}${separator}${m.games.timeClasses[pool.time_class]}` : site;
}

export function gamesCount(n: number): string {
  return n === 1 ? m.insights.gameCount : fmt(m.insights.gamesCount, { n: n.toLocaleString("en-GB") });
}

/** Thinking time: "0.8 s", "4.6 s", "12 s". */
export function secs(ms: number): string {
  const s = ms / 1000;
  return `${s < 10 ? (Math.round(s * 10) / 10).toFixed(1) : Math.round(s)} s`;
}

/** A clock reading: "9:58", "1:00". */
export function clockText(ms: number): string {
  const total = Math.round(ms / 1000);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

/** "10+0" */
export const controlName = (base_s: number, increment_s: number) => timeControl({ base_s, increment_s, days_per_turn: null, time_control: null });

/** The text before and after `{key}` in a message, for a number that is a link. */
export function around(template: string, key: string, vars: Record<string, string | number> = {}): [string, string] {
  let text = template;
  for (const [k, v] of Object.entries(vars)) text = text.replaceAll(`{${k}}`, String(v));
  const [before, after = ""] = text.split(`{${key}}`);
  return [before, after];
}

/** A puzzle theme in words: "hanging piece". */
export const motifName = (theme: string) => themeName(theme, m.puzzles.themeNames);

/** The first letter upper case: "Hanging piece". */
export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A score or share with one decimal under 10 %: "4.2%", "17%". */
export const pct1 = (x: number) => (x < 0.1 ? `${(Math.round(x * 1000) / 10).toFixed(1)}%` : pct(x));
