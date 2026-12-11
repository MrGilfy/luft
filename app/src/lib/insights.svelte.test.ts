import { describe, expect, it } from "vitest";
import { sample, toFilter } from "./insights.svelte";

describe("insights", () => {
  it("shows numbers by sample size", () => {
    expect([0, 4, 5, 9, 10, 200].map(sample)).toEqual(["counts", "counts", "few", "few", "ok", "ok"]);
  });

  it("turns the filters into a game filter", () => {
    const now = 1_000 * 86_400_000;
    const all = toFilter({ source: "all", time: "all", color: "both", period: "all", computers: false }, now);
    expect(all).toMatchObject({ sources: [], time_classes: [], colors: [], from: null, computers: false });
    const some = toFilter({ source: "lichess", time: "rapid", color: "black", period: "3m", computers: true }, now);
    expect(some).toMatchObject({ sources: ["lichess"], time_classes: ["rapid"], colors: ["black"], from: now - 91 * 86_400_000, computers: null });
  });
});
