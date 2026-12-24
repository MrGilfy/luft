import { describe, expect, it } from "vitest";
import { boardStep } from "./size";

// Read from the disk: Vitest hands out stylesheets empty. (A plain string, since the app has no
// Node types.)
const { readFileSync } = await import(/* @vite-ignore */ "node:fs" as string);
const read = (name: string): string => readFileSync(new URL(`../../../../design/system/${name}`, import.meta.url), "utf8");
const css = read("components.css");
const tokens = read("tokens.css");

/** The declarations of a rule, as written in the design system. */
function rule(selector: string): Record<string, string> {
  const at = css.indexOf(`\n${selector} {`);
  const body = css.slice(css.indexOf("{", at) + 1, css.indexOf("}", at)).replace(/\/\*[\s\S]*?\*\//g, "");
  return Object.fromEntries(body.split(";").map((d) => d.split(/:(.*)/s).map((v) => v.trim())).filter((d) => d[0]));
}

/** Works out a length of the stylesheet for a room `percent` wide in a window `vh` high. `off`:
 *  how far the browser is off when it rounds, since 608 can be a hair less than 95 steps of 6.4. */
function length(value: string, vars: Record<string, string>, percent: number, vh: number, off: number): number {
  let s = value;
  while (s.includes("var(")) s = s.replace(/var\((--[\w-]+)\)/g, (_, name) => `(${vars[name]})`);
  s = s
    .replace(/([\d.]+)(px|%|vh)/g, (_, n, unit) => `(${n}*${unit === "px" ? 1 : unit === "%" ? percent / 100 : vh / 100})`)
    .replace(/\bcalc\(/g, "(")
    .replace(/\bmin\(/g, "Math.min(")
    .replace(/\bround\(down,/g, "down(");
  return new Function("down", `return ${s}`)((a: number, b: number) => Math.floor((a + off) / b) * b);
}

const evalbar = /--evalbar-width: ([^;]+);/.exec(tokens)![1];

/** Browsers lay out in steps of 1/64 pixel. */
const HAIR = 1 / 64;

/** The board's size and where it stands in the stage, which centers the column with its margin. */
function layout(screen: string, room: number, vh: number, ratio: number) {
  const col = { ...rule(".board-col"), ...rule(`${screen} .board-col`) };
  const vars = { ...col, "--evalbar-width": evalbar, "--board-step": `${boardStep(ratio)}px` };
  // The worst case: the width comes out a hair short, the margins a hair long.
  const px = (v: string, off = 0) => length(v, vars, room, vh, off);
  const width = px(col.width, -HAIR);
  const board = width - px("var(--beside)");
  return {
    board,
    left: (room - width - px(col["margin-right"], HAIR)) / 2,
    // The names above and below are as high whatever the window: they do not matter here.
    top: (vh - board - px(col["margin-bottom"], HAIR)) / 2,
    // What stays unused: beside the bar and the board, and above and below the board.
    free: Math.min(room - width, vh - px("var(--above)") - board),
  };
}

const screens = [".rv", ".pz", ".op"]; // Review and Analysis; Puzzles and Endgames; Openings and Explorer
const ratios = [1, 1.25, 1.5, 1.75, 2];

describe("board size", () => {
  it("is eight device pixels a step", () => {
    expect([1, 1.25, 2].map(boardStep)).toEqual([8, 6.4, 4]);
    expect(boardStep(0)).toBe(8);
  });

  it("leaves the board a multiple of eight device pixels at every window size, and no more unused than that", () => {
    for (const screen of screens)
      for (const ratio of ratios)
        for (let d = 0; d < 60; d++)
          for (const [room, vh] of [[600 + d, 900], [1100, 700 + d]]) {
            const { board, free } = layout(screen, room, vh, ratio);
            const steps = (board * ratio) / 8;
            expect(Math.abs(steps - Math.round(steps))).toBeLessThan(1e-6);
            expect(free).toBeGreaterThan(-0.06);
            expect(free).toBeLessThan(boardStep(ratio));
          }
  });

  /** The positions a value takes while the window grows by single pixels, repeats left out. */
  const path = (values: number[]) => values.filter((v, i) => i === 0 || Math.abs(v - values[i - 1]) > 1e-6);
  const oneWay = (values: number[], sign: 1 | -1) => path(values).every((v, i, all) => i === 0 || (v - all[i - 1]) * sign > 0);

  it("never moves to and fro while the window is resized by single pixels", () => {
    for (const screen of screens)
      for (const ratio of ratios) {
        const sweep = (at: (d: number) => [number, number]) => Array.from({ length: 200 }, (_, d) => layout(screen, ...at(d), ratio));
        // The width is the limit: the left edge stays, the top gives way as the board grows.
        const wider = sweep((d) => [450 + d, 1000]);
        expect(path(wider.map((s) => s.left))).toHaveLength(1);
        expect(oneWay(wider.map((s) => s.board), 1)).toBe(true);
        expect(oneWay(wider.map((s) => s.top), -1)).toBe(true);
        // The height is the limit: the same the other way round.
        const higher = sweep((d) => [1200, 660 + d]);
        expect(path(higher.map((s) => s.top))).toHaveLength(1);
        expect(oneWay(higher.map((s) => s.board), 1)).toBe(true);
        expect(oneWay(higher.map((s) => s.left), -1)).toBe(true);
        // Room to spare at the sides: the board keeps its size and follows the middle.
        const spare = sweep((d) => [1200 + d, 700]);
        expect(path(spare.map((s) => s.board))).toHaveLength(1);
        expect(oneWay(spare.map((s) => s.left), 1)).toBe(true);
      }
  });
});
