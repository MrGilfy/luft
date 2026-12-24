import { describe, expect, it, vi } from "vitest";
import { ARROW, arrowSvg, OWN_ARROW } from "./arrows";
import { drawColor, Pen, squareAt, type Drawing } from "./drawings";

const none = { ctrlKey: false, altKey: false, shiftKey: false };
const ctrl = { ...none, ctrlKey: true };
const alt = { ...none, altKey: true };
const shift = { ...none, shiftKey: true };

function pen() {
  const seen = vi.fn<(list: readonly Drawing[]) => void>();
  const p = new Pen(seen);
  const draw = (from: string, to: string, keys = none) => {
    p.down(2, from);
    p.up(2, to, keys);
  };
  return { p, seen, draw };
}

describe("drawings on the board", () => {
  it("shows nothing while the right button is down, the arrow only once it is up", () => {
    const { p, seen } = pen();
    p.down(2, "e2");
    expect(seen).not.toHaveBeenCalled();
    expect(p.list).toEqual([]);
    p.up(2, "e4", none);
    expect(seen).toHaveBeenCalledTimes(1);
    expect(p.list).toEqual([{ from: "e2", to: "e4", color: "orange" }]);
  });

  it("keeps any number of arrows and squares", () => {
    const { p, draw } = pen();
    const files = [..."abcdefgh"];
    for (const f of files) draw(`${f}2`, `${f}4`);
    for (const f of files) draw(`${f}7`, `${f}7`);
    expect(p.list).toHaveLength(16);
    expect(p.list.filter((d) => d.from === d.to).every((d) => d.color === "red")).toBe(true);
  });

  it("removes the same drawing in the same color and recolors it in another", () => {
    const { p, draw } = pen();
    draw("g1", "f3");
    draw("d4", "d4");
    draw("g1", "f3", shift);
    expect(p.list).toEqual([
      { from: "d4", to: "d4", color: "red" },
      { from: "g1", to: "f3", color: "green" },
    ]);
    draw("g1", "f3", shift);
    draw("d4", "d4", alt);
    expect(p.list).toEqual([{ from: "d4", to: "d4", color: "blue" }]);
    // The other direction is another arrow.
    draw("a1", "a8");
    draw("a8", "a1");
    expect(p.list).toHaveLength(3);
  });

  it("clears everything on a left click on the board and for another position", () => {
    const { p, draw } = pen();
    draw("e2", "e4");
    draw("d4", "d4");
    p.down(0, null); // beside the board
    expect(p.list).toHaveLength(2);
    p.down(0, "a5");
    expect(p.list).toEqual([]);
    draw("e2", "e4");
    p.clear();
    expect(p.list).toEqual([]);
    // A drag under way belongs to the position before.
    p.down(2, "e2");
    p.clear();
    p.up(2, "e4", none);
    expect(p.list).toEqual([]);
  });

  it("knows only the user's drawings, so a click leaves the app's arrows alone", () => {
    const { p, seen, draw } = pen();
    p.down(0, "e4"); // only the app's arrows are on the board: nothing to report
    p.clear();
    expect(seen).not.toHaveBeenCalled();
    draw("e2", "e4", shift);
    p.down(0, "e4");
    expect(seen.mock.calls.map(([list]) => list.length)).toEqual([1, 0]);
    // The same move and color, and still another look: slim with a contour, broad and plain.
    expect(arrowSvg("e2", "e4", "better", "white")).toContain("app-arrow");
    expect(OWN_ARROW.shaft).toBeGreaterThan(ARROW.shaft);
  });

  it("draws nothing when a drag starts or ends outside the board", () => {
    const { p, draw } = pen();
    p.down(2, "e2");
    p.up(2, null, none);
    p.up(2, "e4", none);
    p.down(2, null);
    p.up(2, "e4", none);
    expect(p.list).toEqual([]);
    draw("e2", "e4");
    expect(p.list).toHaveLength(1);
  });

  it("takes the color from the keys: Ctrl swaps, Alt blue, Shift green", () => {
    expect([none, ctrl, alt, shift].map((k) => drawColor(false, k))).toEqual(["orange", "red", "blue", "green"]);
    expect([none, ctrl, alt, shift].map((k) => drawColor(true, k))).toEqual(["red", "orange", "blue", "green"]);
    expect(drawColor(false, { ...ctrl, altKey: true })).toBe("blue"); // AltGr on Windows
  });

  it("finds the square from either side", () => {
    expect(squareAt(0.01, 0.99, "white")).toBe("a1");
    expect(squareAt(0.01, 0.99, "black")).toBe("h8");
    expect(squareAt(0.6, 0.55, "white")).toBe("e4");
    expect(squareAt(0.6, 0.55, "black")).toBe("d5");
    expect(squareAt(1, 0.5, "white")).toBeNull();
    expect(squareAt(0.5, -0.01, "white")).toBeNull();
  });
});
