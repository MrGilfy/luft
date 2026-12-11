import { describe, expect, it } from "vitest";
import { spread } from "./graph";

describe("spread (graph dots)", () => {
  it("keeps points that are far enough apart", () => {
    expect(spread([10, 30, 50], 9, 4, 360)).toEqual([10, 30, 50]);
  });
  it("lays out a cluster evenly around its center", () => {
    const out = spread([100, 104, 108, 112], 9, 4, 360);
    for (let i = 1; i < out.length; i++) expect(out[i] - out[i - 1]).toBeCloseTo(9);
    expect((out[0] + out[3]) / 2).toBeCloseTo(106);
  });
  it("never overlaps, also when clusters push into each other", () => {
    const xs = [50, 52, 54, 56, 58, 60, 62, 64, 70, 72];
    const out = spread(xs, 9, 4, 360);
    for (let i = 1; i < out.length; i++) expect(out[i] - out[i - 1]).toBeGreaterThanOrEqual(9 - 1e-9);
  });
  it("stays inside the graph at the edges", () => {
    expect(spread([2, 3], 9, 4, 360)[0]).toBe(4);
    const right = spread([358, 359], 9, 4, 360);
    expect(right[1]).toBeLessThanOrEqual(360);
  });
});
