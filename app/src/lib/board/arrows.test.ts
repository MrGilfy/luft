import { describe, expect, it } from "vitest";
import { ARROW, arrowPoints, arrowSvg, OWN_ARROW, ownArrowPoints } from "./arrows";

type Point = [number, number];
const mid = (a: Point, b: Point): Point => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
const parse = (s: string) => s.split(" ").map((p) => p.split(",").map(Number) as Point);
/** Middle of the shaft's start, and of the head's base. */
const startOf = (pts: Point[]) => mid(pts[0], pts[pts.length - 1]);
const baseOf = (pts: Point[]) => mid(pts[(pts.length - 1) / 2 - 1], pts[(pts.length - 1) / 2 + 1]);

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
    expect(Math.abs(pts[1][0])).toBeCloseTo(ARROW.shaft / 2);
  });

  it("starts 0.36 squares from the center in every direction, along the arrow", () => {
    // Straight, diagonal and oblique (2, -7: a1 to c8), the app's shape and the user's.
    for (const shape of [ARROW, OWN_ARROW])
      for (const [x, y] of [[0, -3], [1, 0], [-7, 0], [2, 2], [-1, 1], [7, -7], [2, -7], [-3, 1], [5, 4]]) {
        const [sx, sy] = startOf(arrowPoints(0, 0, x, y, shape));
        const len = Math.hypot(x, y);
        expect(sx).toBeCloseTo((0.36 * x) / len);
        expect(sy).toBeCloseTo((0.36 * y) / len);
      }
  });

  it("starts an L 0.36 squares from the center along its long leg", () => {
    for (const [x, y, sx, sy] of [[1, -2, 0, -0.36], [-1, 2, 0, 0.36], [-2, 1, -0.36, 0], [2, 1, 0.36, 0]]) {
      const start = startOf(arrowPoints(0, 0, x, y));
      expect(start[0]).toBeCloseTo(sx);
      expect(start[1]).toBeCloseTo(sy);
    }
  });

  it("keeps shaft and tip on the centers of the squares, in the corners and from either side", () => {
    const corners = ["a1", "h1", "a8", "h8"];
    for (const side of ["white", "black"] as const) {
      const center = (sq: string): Point => {
        const [f, r] = [sq.charCodeAt(0) - 97, Number(sq[1]) - 1];
        return side === "white" ? [f + 0.5, 7.5 - r] : [7.5 - f, r + 0.5];
      };
      for (const from of corners)
        for (const to of corners.filter((c) => c !== from)) {
          const [a, b] = [center(from), center(to)];
          // The app's arrow counts from its own square, in hundredths.
          const app = parse(/points="([^"]+)"/.exec(arrowSvg(from as "a1", to as "a1", "better", side))![1]);
          const own = parse(ownArrowPoints(from, to, side));
          for (const pts of [own, app.map(([x, y]): Point => [a[0] + (x - 50) / 100, a[1] + (y - 50) / 100])]) {
            const tip = pts[(pts.length - 1) / 2];
            expect(Math.hypot(tip[0] - b[0], tip[1] - b[1])).toBeLessThan(0.002);
            const start = startOf(pts);
            expect(Math.hypot(start[0] - a[0], start[1] - a[1])).toBeCloseTo(0.36, 2);
            // Start, base of the head and both centers on one line.
            for (const [x, y] of [start, baseOf(pts)]) {
              const off = ((x - a[0]) * (b[1] - a[1]) - (y - a[1]) * (b[0] - a[0])) / Math.hypot(b[0] - a[0], b[1] - a[1]);
              expect(Math.abs(off)).toBeLessThan(0.002);
            }
          }
        }
    }
  });

  it("leaves a shaft before the head on the way to the next square", () => {
    const pts = arrowPoints(0, 0, 0, 1, OWN_ARROW);
    expect(pts[1][1] - pts[0][1]).toBeGreaterThan(0.15);
    expect(pts[3]).toEqual([0, 1]);
  });

  it("draws the user's arrows from either side, an L for a knight jump, unlike the app's", () => {
    expect(parse(ownArrowPoints("e2", "e4", "white"))[3]).toEqual([4.5, 4.5]);
    expect(parse(ownArrowPoints("e2", "e4", "black"))[3]).toEqual([3.5, 3.5]);
    expect(parse(ownArrowPoints("g1", "f3", "white"))).toHaveLength(9);
    expect(parse(ownArrowPoints("a1", "h8", "black"))).toHaveLength(7);
    expect(OWN_ARROW.shaft).toBeGreaterThan(ARROW.shaft * 1.4);
    expect(arrowSvg("e2", "e4", "better", "white")).toContain('class="app-arrow"');
  });

  it("places custom SVG relative to the origin square and follows the orientation", () => {
    expect(arrowSvg("e2", "e4", "better", "white")).toContain("50.0,-150.0");
    expect(arrowSvg("e2", "e4", "better", "black")).toContain("50.0,250.0");
    expect(arrowSvg("g1", "f3", "threat", "white")).toContain("var(--arrow-threat)");
  });
});
