import { describe, expect, it } from "vitest";
import { readFilters, sample, toFilter } from "./insights.svelte";

describe("insights", () => {
  it("shows numbers by sample size", () => {
    expect([0, 4, 5, 9, 10, 200].map(sample)).toEqual(["counts", "counts", "few", "few", "ok", "ok"]);
  });

  it("turns the filters into a game filter", () => {
    const now = 1_000 * 86_400_000;
    const all = toFilter({ sources: [], times: [], colors: [], period: "all", from: "", to: "", opponents: "people" }, now);
    expect(all).toMatchObject({ sources: [], time_classes: [], colors: [], from: null, to: null, computers: false });
    const some = toFilter({ sources: ["lichess", "pgn"], times: ["bullet", "rapid"], colors: ["black"], period: "90", from: "", to: "", opponents: "all" }, now);
    expect(some).toMatchObject({
      sources: ["lichess", "pgn"],
      time_classes: ["ultrabullet", "bullet", "rapid"],
      colors: ["black"],
      from: now - 90 * 86_400_000,
      computers: null,
    });
    const custom = toFilter({ sources: [], times: [], colors: [], period: "custom", from: "2026-11-01", to: "2026-11-30", opponents: "computers" }, now);
    expect(custom.computers).toBe(true);
    expect(custom.from).toBe(new Date(2026, 10, 1).getTime());
    expect(custom.to).toBe(new Date(2026, 10, 30, 23, 59, 59, 999).getTime());
  });

  it("takes over the filters stored before, one value each", () => {
    expect(readFilters({ source: "lichess", time: "ultrabullet", color: "both", period: "3m", computers: true })).toEqual({
      sources: ["lichess"],
      times: ["bullet"],
      colors: [],
      period: "90",
      from: "",
      to: "",
      opponents: "all",
    });
    expect(readFilters({ source: "all", time: "all", color: "white", period: "12m", computers: false })).toMatchObject({ sources: [], times: [], colors: ["white"], period: "365", opponents: "people" });
    expect(readFilters(null)).toMatchObject({ sources: [], period: "all" });
  });
});
