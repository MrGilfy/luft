import { describe, expect, it } from "vitest";
import { activeCount, filterSentence, timeGroupsOf, toQuery, type Filters } from "./games.svelte";
import { migratePeriod } from "./period";

const none: Filters = { sources: [], times: [], outcomes: [], colors: [], modes: [], period: "all", from: "", to: "", query: "" };

describe("game list filters", () => {
  it("says what the filters keep as a sentence", () => {
    expect(filterSentence(none)).toBe("All games.");
    expect(filterSentence({ ...none, times: ["blitz", "rapid"], colors: ["black"], period: "30" })).toBe("Blitz and rapid games, as Black, last 30 days.");
    expect(filterSentence({ ...none, outcomes: ["win", "draw"], sources: ["lichess"], modes: ["rated"], period: "custom", from: "2026-11-01", to: "2026-12-18" })).toBe(
      "All games, won and drawn on Lichess, rated only, 1 Nov 2026 to 18 Dec 2026.",
    );
    // Both colors or both modes is no filter worth saying.
    expect(filterSentence({ ...none, colors: ["white", "black"], modes: ["rated", "casual"] })).toBe("All games.");
  });

  it("counts the period as a filter", () => {
    expect(activeCount(none)).toBe(0);
    expect(activeCount({ ...none, times: ["blitz", "rapid"], period: "90" })).toBe(2);
  });

  it("offers only the time groups there are games for", () => {
    expect(timeGroupsOf(["ultrabullet", "blitz"])).toEqual(["bullet", "blitz"]);
    expect(toQuery({ ...none, times: ["bullet"] }).time_classes).toEqual(["ultrabullet", "bullet"]);
  });

  it("takes over old periods", () => {
    expect(["7", "30", "3m", "12m", "365", "all", "custom", "x"].map(migratePeriod)).toEqual(["30", "30", "90", "365", "365", "all", "custom", "all"]);
  });
});
