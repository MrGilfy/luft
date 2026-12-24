// Formatting for the game list. Every word comes from the message catalog; dates use
// English month and weekday names (the app is English only for now).

import { fmt, m } from "./i18n";
import type { GameRow, PlayerRow, Side } from "./ipc";

const LOCALE = "en-GB";

/** Minutes as Lichess writes them: ¼, ½, ¾, 1, 1.5, 3 … */
function minutes(seconds: number): string {
  const fractions: Record<number, string> = { 15: "¼", 30: "½", 45: "¾" };
  if (seconds in fractions) return fractions[seconds];
  const min = seconds / 60;
  return Number.isInteger(min) ? String(min) : String(Math.round(min * 10) / 10);
}

/** `3+2`, `½+0`, `3 days`, or the raw value. */
export function timeControl(g: Pick<GameRow, "base_s" | "increment_s" | "days_per_turn" | "time_control">): string {
  if (g.time_control === "unlimited") return m.games.unlimited;
  if (g.days_per_turn) return g.days_per_turn === 1 ? m.games.day : fmt(m.games.days, { n: g.days_per_turn });
  if (g.base_s !== null) return `${minutes(g.base_s)}+${g.increment_s ?? 0}`;
  return g.time_control ?? "–";
}

function startOfDay(ms: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/** Local calendar day, as a key for grouping. */
export function dayKey(ms: number): number {
  return startOfDay(ms);
}

/** "Today", "Yesterday", "Mon 30 Nov", "Mon 30 Nov 2025" (other years). */
export function dayLabel(ms: number, now = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);
  if (days === 0) return m.games.today;
  if (days === 1) return m.games.yesterday;
  const d = new Date(ms);
  const weekday = d.toLocaleDateString(LOCALE, { weekday: "short" });
  const month = d.toLocaleDateString(LOCALE, { month: "short" });
  const year = d.getFullYear() === new Date(now).getFullYear() ? "" : ` ${d.getFullYear()}`;
  return `${weekday} ${d.getDate()} ${month}${year}`;
}

/** Local time of day, `19:32`. */
export function timeOfDay(ms: number): string {
  return new Date(ms).toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit", hour12: false });
}

/** "Tuesday, 1 December 2026, 19:32" */
export function longDate(ms: number): string {
  const date = new Date(ms).toLocaleDateString(LOCALE, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  return `${date}, ${timeOfDay(ms)}`;
}

export type Precision = "time" | "day" | "month" | "year";

/** A date without a time of day is a calendar date: read it in UTC, not shifted to local time. */
function calendarDate(ms: number): Date {
  const d = new Date(ms);
  return new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate());
}

/** Group of the game list a game belongs to: its day, or its month or year for PGN dates
 *  like `1858.??.??`. */
export function dayGroup(ms: number, precision: Precision, now = Date.now()): { key: string; label: string } {
  const d = new Date(ms);
  switch (precision) {
    case "year":
      return { key: `y${d.getUTCFullYear()}`, label: String(d.getUTCFullYear()) };
    case "month":
      return {
        key: `m${d.getUTCFullYear()}-${d.getUTCMonth()}`,
        label: calendarDate(ms).toLocaleDateString(LOCALE, { month: "long", year: "numeric" }),
      };
    case "day": {
      const local = calendarDate(ms).getTime();
      return { key: `d${local}`, label: dayLabel(local, now) };
    }
    default:
      return { key: `d${dayKey(ms)}`, label: dayLabel(ms, now) };
  }
}

/** The date as exact as it is known: "Tuesday, 1 December 2026, 19:32", "17 May 2020",
 *  "March 1924", "1858". */
export function playedDate(ms: number, precision: Precision): string {
  switch (precision) {
    case "year":
      return String(new Date(ms).getUTCFullYear());
    case "month":
      return calendarDate(ms).toLocaleDateString(LOCALE, { month: "long", year: "numeric" });
    case "day":
      return calendarDate(ms).toLocaleDateString(LOCALE, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
    default:
      return longDate(ms);
  }
}

/** "just now", "4 min ago", "3 h ago", "2 days ago". */
export function ago(ms: number, now = Date.now()): string {
  const minutesAgo = Math.floor((now - ms) / 60_000);
  if (minutesAgo < 1) return m.sync.justNow;
  if (minutesAgo < 60) return fmt(m.sync.minutesAgo, { n: minutesAgo });
  const hours = Math.floor(minutesAgo / 60);
  if (hours < 24) return fmt(m.sync.hoursAgo, { n: hours });
  return fmt(m.sync.daysAgo, { n: Math.floor(hours / 24) });
}

/** "1 December 2026" (no time of day). */
export function dayDate(ms: number): string {
  return new Date(ms).toLocaleDateString(LOCALE, { day: "numeric", month: "long", year: "numeric" });
}

/** The date of a downloaded file ("1 December 2026"), null when the server named none. */
export function fileDate(date: string | null): string | null {
  const ms = Date.parse(date ?? "");
  return Number.isNaN(ms) ? null : dayDate(ms);
}

/** "1 Dec 2026" */
export function headDay(ms: number): string {
  return new Date(ms).toLocaleDateString(LOCALE, { day: "numeric", month: "short", year: "numeric" });
}

/** "1 Dec 26" (compact, for charts and lists of dates). */
export function shortDate(ms: number): string {
  return new Date(ms).toLocaleDateString(LOCALE, { day: "numeric", month: "short", year: "2-digit" });
}

/** A rough duration: "under a minute", "about 7 min", "about 1 h 05 min". */
export function about(seconds: number): string {
  const minutes = Math.round(seconds / 60);
  if (minutes < 1) return m.time.underMinute;
  if (minutes < 60) return fmt(m.time.minutes, { n: minutes });
  return fmt(m.time.hours, { h: Math.floor(minutes / 60), m: String(minutes % 60).padStart(2, "0") });
}

/** "312 MB" (decimal megabytes, as download sizes are given). */
export function megabytes(bytes: number): string {
  return `${Math.round(bytes / 1_000_000).toLocaleString(LOCALE)} MB`;
}

/** "3,016,486" */
export function count(n: number): string {
  return n.toLocaleString(LOCALE);
}

/** `2026/09` → "September 2026". */
export function monthLabel(label: string): string {
  const [year, month] = label.split("/").map(Number);
  if (!year || !month) return label;
  return new Date(year, month - 1, 1).toLocaleDateString(LOCALE, { month: "long", year: "numeric" });
}

/** `0:42` */
export function countdown(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Signed with a real minus sign: `+6`, `−7`, `±0`. */
export function signed(n: number): string {
  return n > 0 ? `+${n}` : n < 0 ? `−${-n}` : "±0";
}

export function ratingChange(p: PlayerRow): number | null {
  return p.rating_before !== null && p.rating_after !== null ? p.rating_after - p.rating_before : null;
}

export function player(g: GameRow, side: Side): PlayerRow {
  return side === "white" ? g.white : g.black;
}

export function other(side: Side): Side {
  return side === "white" ? "black" : "white";
}

/** Full moves of a game (rounded up). */
export function fullMoves(plies: number): number {
  return Math.ceil(plies / 2);
}

/** Half-move pairs for the move list. A start position with Black to move begins `1... e5`. */
export function movePairs(sans: string[], initialFen: string | null): { no: number; white: string | null; black: string | null }[] {
  const fields = initialFen?.split(" ") ?? [];
  const blackFirst = fields[1] === "b";
  let no = Number(fields[5]) || 1;
  const pairs: { no: number; white: string | null; black: string | null }[] = [];
  let i = 0;
  if (blackFirst && sans.length > 0) {
    pairs.push({ no, white: null, black: sans[0] });
    i = 1;
    no += 1;
  }
  for (; i < sans.length; i += 2, no += 1) {
    pairs.push({ no, white: sans[i], black: sans[i + 1] ?? null });
  }
  return pairs;
}
