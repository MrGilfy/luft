// The period of a filter, the same in Review and Insights (owner, 2026-12-18): the last 30 days,
// 3 months, 12 months, all, or a custom range of two local dates.

export type Period = "30" | "90" | "365" | "all" | "custom";
export const PERIODS: Period[] = ["30", "90", "365", "all", "custom"];

const DAY = 86_400_000;

/** A stored period from before: "7" (Review's last 7 days) becomes 30 days, Insights' "3m" and
 *  "12m" become 90 and 365 days; anything unknown is All. */
export function migratePeriod(value: unknown): Period {
  if (value === "7") return "30";
  if (value === "3m") return "90";
  if (value === "12m") return "365";
  return PERIODS.includes(value as Period) ? (value as Period) : "all";
}

/** `YYYY-MM-DD` as a local day: its first or its last millisecond. */
export function localDay(value: string, endOfDay: boolean): number | null {
  const [y, mo, d] = value.split("-").map(Number);
  if (!y || !mo || !d) return null;
  return endOfDay ? new Date(y, mo - 1, d, 23, 59, 59, 999).getTime() : new Date(y, mo - 1, d).getTime();
}

/** The `played_at` range of a period (UTC ms; `null` for open). */
export function periodRange(period: Period, from: string, to: string, now = Date.now()): { from: number | null; to: number | null } {
  if (period === "custom") return { from: localDay(from, false), to: localDay(to, true) };
  if (period === "all") return { from: null, to: null };
  return { from: now - Number(period) * DAY, to: null };
}
