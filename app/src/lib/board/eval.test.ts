import { describe, expect, it } from "vitest";
import { formatScore, formatScoreShort, winningChances } from "./eval";

describe("eval", () => {
  it("follows the Lichess winning-chances curve", () => {
    expect(winningChances({ kind: "cp", value: 0 })).toBe(0);
    expect(winningChances({ kind: "cp", value: 100 })).toBeCloseTo(0.1821, 3);
    expect(winningChances({ kind: "cp", value: 5000 })).toBeCloseTo(winningChances({ kind: "cp", value: 1000 }));
    expect(winningChances({ kind: "mate", value: 1 })).toBeGreaterThan(0.99);
    expect(winningChances({ kind: "mate", value: -2 })).toBeLessThan(-0.99);
  });

  it("formats scores", () => {
    expect(formatScore({ kind: "cp", value: 42 })).toBe("+0.4");
    expect(formatScore({ kind: "cp", value: -310 })).toBe("−3.1");
    expect(formatScore({ kind: "cp", value: 2 })).toBe("0.0");
    expect(formatScore({ kind: "mate", value: 5 })).toBe("#5");
    expect(formatScore({ kind: "mate", value: -3 })).toBe("#−3");
  });
});

describe("formatScoreShort (eval bar)", () => {
  it("keeps one decimal below 10 and drops it from 10 upward", () => {
    expect(formatScoreShort({ kind: "cp", value: 994 })).toBe("+9.9");
    expect(formatScoreShort({ kind: "cp", value: 1130 })).toBe("+11");
    expect(formatScoreShort({ kind: "cp", value: -2450 })).toBe("−25");
    expect(formatScoreShort({ kind: "cp", value: 15000 })).toBe("+99");
  });
  it("shows mates without the sign", () => {
    expect(formatScoreShort({ kind: "mate", value: -12 })).toBe("#12");
  });
});
