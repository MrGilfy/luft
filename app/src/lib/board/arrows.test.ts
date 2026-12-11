import { describe, expect, it } from "vitest";
import { arrowPoints, arrowSvg } from "./arrows";

describe("arrows", () => {
  it("draws straight arrows as one seven-point outline ending at the target", () => {
    const pts = arrowPoints(0, 0, 0, -3);
    expect(pts).toHaveLength(7);
    expect(pts[3]).toEqual([0, -3]);
  });

  it("draws knight jumps as an L along the long leg first", () => {
    const pts = arrowPoints(0, 0, 1, -2); // e.g. g1 → h3 seen from White: up two, right one
    expect(pts).toHaveLength(9);
    expect(pts[4]).toEqual([1, -2]);
    // The corner lies on the long leg (x stays 0 until the turn).
    expect(Math.abs(pts[1][0])).toBeCloseTo(0.08);
  });

  it("places custom SVG relative to the origin square and follows the orientation", () => {
    expect(arrowSvg("e2", "e4", "better", "white")).toContain("50.0,-150.0");
    expect(arrowSvg("e2", "e4", "better", "black")).toContain("50.0,250.0");
    expect(arrowSvg("g1", "f3", "threat", "white")).toContain("var(--arrow-threat)");
  });
});
