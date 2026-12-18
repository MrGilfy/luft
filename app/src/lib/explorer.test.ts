import { describe, expect, it } from "vitest";
import { compact, share, wdl } from "./explorer";
import { en } from "./i18n/en";
import { BANDS } from "./explorer";

describe("the explorer's numbers", () => {
  it("splits a move's games into percentages that add up to 100", () => {
    expect(wdl({ white: 1, draws: 1, black: 1 })).toEqual([34, 33, 33]);
    expect(wdl({ white: 203153, draws: 16450, black: 188182 })).toEqual([50, 4, 46]);
    expect(wdl({ white: 0, draws: 0, black: 0 })).toEqual([0, 0, 0]);
    for (const r of [{ white: 7, draws: 2, black: 3 }, { white: 1, draws: 0, black: 2 }]) expect(wdl(r).reduce((a, b) => a + b)).toBe(100);
  });

  it("shows shares and counts short", () => {
    expect(share({ white: 44, draws: 0, black: 0 }, 100)).toBe("44");
    expect(share({ white: 1, draws: 0, black: 0 }, 1000)).toBe("<1");
    expect([940, 1000, 1234, 36_400, 408_000, 1_400_000].map(compact)).toEqual(["940", "1k", "1.2k", "36k", "408k", "1.4M"]);
  });

  it("has a label for every band", () => {
    for (const b of BANDS) expect(en.explorer.bands[b]).toBeTruthy();
  });
});
