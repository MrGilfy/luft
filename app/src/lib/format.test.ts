import { describe, expect, it } from "vitest";
import { ago, countdown, dayGroup, dayLabel, fileDate, headDay, monthLabel, movePairs, playedDate, signed, timeControl } from "./format";

const tc = (base_s: number | null, increment_s: number | null, days_per_turn: number | null = null) =>
  timeControl({ base_s, increment_s, days_per_turn, time_control: null });

describe("format", () => {
  it("writes time controls like the platforms", () => {
    expect(tc(180, 2)).toBe("3+2");
    expect(tc(60, 0)).toBe("1+0");
    expect(tc(30, 0)).toBe("½+0");
    expect(tc(15, 0)).toBe("¼+0");
    expect(tc(90, 0)).toBe("1.5+0");
    expect(tc(null, null, 1)).toBe("1 day");
    expect(tc(null, null, 3)).toBe("3 days");
    expect(timeControl({ base_s: null, increment_s: null, days_per_turn: null, time_control: null })).toBe("–");
    expect(timeControl({ base_s: null, increment_s: null, days_per_turn: null, time_control: "unlimited" })).toBe("Unlimited");
  });

  it("names a file's date only when there is one", () => {
    expect(fileDate("Tue, 01 Dec 2026 12:55:29 GMT")).toBe("1 December 2026");
    expect(fileDate(null)).toBeNull();
    expect(fileDate("")).toBeNull();
    expect(fileDate("no date")).toBeNull();
  });

  it("names days relative to today", () => {
    const now = new Date(2026, 11, 1, 21, 0).getTime();
    expect(dayLabel(new Date(2026, 11, 1, 0, 5).getTime(), now)).toBe("Today");
    expect(dayLabel(new Date(2026, 10, 30, 23, 59).getTime(), now)).toBe("Yesterday");
    expect(dayLabel(new Date(2026, 10, 29, 12).getTime(), now)).toBe("Sun 29 Nov");
    expect(dayLabel(new Date(2025, 10, 29, 12).getTime(), now)).toBe("Sat 29 Nov 2025");
  });

  it("relative times, months, countdowns, signs", () => {
    const now = 10_000_000_000;
    expect(ago(now - 30_000, now)).toBe("just now");
    expect(ago(now - 4 * 60_000, now)).toBe("4 min ago");
    expect(ago(now - 3 * 3_600_000, now)).toBe("3 h ago");
    expect(ago(now - 50 * 3_600_000, now)).toBe("2 days ago");
    expect(monthLabel("2026/09")).toBe("September 2026");
    expect(countdown(42)).toBe("0:42");
    expect(countdown(60)).toBe("1:00");
    expect(signed(6)).toBe("+6");
    expect(signed(-7)).toBe("−7");
    expect(signed(0)).toBe("±0");
  });

  it("shows incomplete PGN dates as exact as they are", () => {
    const y1858 = Date.UTC(1858, 0, 1);
    expect(dayGroup(y1858, "year")).toEqual({ key: "y1858", label: "1858" });
    expect(playedDate(y1858, "year")).toBe("1858");
    expect(dayGroup(Date.UTC(1924, 2, 1), "month").label).toBe("March 1924");
    expect(playedDate(Date.UTC(2020, 4, 17), "day")).toBe("Sunday, 17 May 2020");
    // A calendar date is not shifted by the time zone.
    expect(dayGroup(Date.UTC(2020, 4, 17), "day", Date.UTC(2026, 0, 1)).label).toBe("Sun 17 May 2020");
  });

  it("pairs moves, also when Black starts", () => {
    expect(movePairs(["e4", "e5", "Nf3"], null)).toEqual([
      { no: 1, white: "e4", black: "e5" },
      { no: 2, white: "Nf3", black: null },
    ]);
    expect(movePairs(["Kd7", "e5"], "4k3/8/8/8/4P3/8/8/4K3 b - - 0 12")).toEqual([
      { no: 12, white: null, black: "Kd7" },
      { no: 13, white: "e5", black: null },
    ]);
  });
});

it("shortens the month in the review's head", () => {
  expect(headDay(new Date(2026, 8, 28).getTime())).toMatch(/^28 Sept? 2026$/);
});
