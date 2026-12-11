import { describe, expect, it } from "vitest";
import { en } from "./en";
import { fmt } from "./index";

function leaves(obj: object, prefix = ""): [string, string][] {
  return Object.entries(obj).flatMap(([key, value]) =>
    typeof value === "string" ? [[prefix + key, value] as [string, string]] : leaves(value, `${prefix}${key}.`),
  );
}

describe("message catalog", () => {
  it("has no empty or untrimmed messages", () => {
    for (const [key, value] of leaves(en)) {
      expect(value.trim(), key).not.toBe("");
      expect(value, key).toBe(value.trim());
    }
  });

  it("uses well-formed placeholders only", () => {
    for (const [key, value] of leaves(en)) {
      const braces = value.match(/[{}]/g) ?? [];
      const placeholders = value.match(/\{\w+(\|[^|{}]*\|[^|{}]*)?\}/g) ?? [];
      expect(braces.length, key).toBe(placeholders.length * 2);
    }
  });
});

describe("sidebar status", () => {
  it("keeps titles short enough for the sidebar", () => {
    const q = en.review.queue;
    const titles = [q.analyzing, q.analyzingOne, q.held, q.heldOne, q.play, q.noEngine, q.puzzles].map((t) => fmt(t, { n: 999 }));
    for (const t of titles) expect(t.length, t).toBeLessThanOrEqual(19);
    expect(fmt(q.progress, { done: 999, total: 999 }).length).toBeLessThanOrEqual(22);
    expect(fmt(q.puzzleProgress, { done: 999, total: 999 }).length).toBeLessThanOrEqual(22);
  });
});

describe("fmt", () => {
  it("fills placeholders and keeps unknown ones visible", () => {
    expect(fmt("Saved {file}.", { file: "a.pgn" })).toBe("Saved a.pgn.");
    expect(fmt("{a} {b}", { a: 1 })).toBe("1 {b}");
  });

  it("picks singular or plural", () => {
    expect(fmt("{n} {n|game|games}", { n: 1 })).toBe("1 game");
    expect(fmt("{n} {n|game|games}", { n: 2 })).toBe("2 games");
    expect(fmt("{n} {n|game|games}", { n: "1,000" })).toBe("1,000 games");
    expect(fmt("Import {n} {n|game|games}", { n: "1" })).toBe("Import 1 game");
    expect(fmt("{n|game|games}", {})).toBe("{n|game|games}");
  });

  it("counts games right everywhere", () => {
    for (const [key, value] of leaves(en)) {
      expect(fmt(value, { n: 1, m: 1, total: 1, games: 1, added: 1, analyzed: 1, count: 1 }), key).not.toMatch(/\b1 (games|moves|times|positions|files|puzzles)\b/);
    }
  });
});
