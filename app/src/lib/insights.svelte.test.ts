import { render } from "svelte/server";
import { describe, expect, it } from "vitest";
import UpdateLine from "../components/insights/UpdateLine.svelte";
import type { AnalysisStatus } from "./ipc";
import { readFilters, sample, toFilter, updateState } from "./insights.svelte";

describe("insights", () => {
  it("shows numbers by sample size", () => {
    expect([0, 4, 5, 9, 10, 200].map(sample)).toEqual(["counts", "counts", "few", "few", "ok", "ok"]);
  });

  it("turns the filters into a game filter", () => {
    const now = 1_000 * 86_400_000;
    const all = toFilter({ sources: [], times: [], colors: [], period: "all", from: "", to: "", opponents: "people" }, now);
    expect(all).toMatchObject({ sources: [], time_classes: [], colors: [], from: null, to: null, computers: false });
    const some = toFilter({ sources: ["lichess", "pgn"], times: ["bullet", "rapid"], colors: ["black"], period: "90", from: "", to: "", opponents: "all" }, now);
    expect(some).toMatchObject({
      sources: ["lichess", "pgn"],
      time_classes: ["ultrabullet", "bullet", "rapid"],
      colors: ["black"],
      from: now - 90 * 86_400_000,
      computers: null,
    });
    const custom = toFilter({ sources: [], times: [], colors: [], period: "custom", from: "2026-11-01", to: "2026-11-30", opponents: "computers" }, now);
    expect(custom.computers).toBe(true);
    expect(custom.from).toBe(new Date(2026, 10, 1).getTime());
    expect(custom.to).toBe(new Date(2026, 10, 30, 23, 59, 59, 999).getTime());
  });

  it("takes over the filters stored before, one value each", () => {
    expect(readFilters({ source: "lichess", time: "ultrabullet", color: "both", period: "3m", computers: true })).toEqual({
      sources: ["lichess"],
      times: ["bullet"],
      colors: [],
      period: "90",
      from: "",
      to: "",
      opponents: "all",
    });
    expect(readFilters({ source: "all", time: "all", color: "white", period: "12m", computers: false })).toMatchObject({ sources: [], times: [], colors: ["white"], period: "365", opponents: "people" });
    expect(readFilters(null)).toMatchObject({ sources: [], period: "all" });
  });
});

describe("games with an earlier version's rating", () => {
  const status = (over: Partial<AnalysisStatus> = {}): AnalysisStatus => ({ state: "running", game_id: 1, done: 3, total: 80, queued: 20, held: false, error: null, remaining_s: 120, ...over });
  const old = (games: number, waiting: number) => ({ games, waiting, ms: games * 9000 });

  it("offers Update all until every game is asked for, then says that it runs or is paused", () => {
    expect(updateState(old(0, 0), status(), false)).toBe("none");
    expect(updateState(old(287, 0), status({ state: "idle", queued: 0 }), false)).toBe("ask");
    expect(updateState(old(300, 13), status(), false), "the newest ones run by themselves").toBe("ask");
    expect(updateState(old(287, 287), status(), false)).toBe("running");
    expect(updateState(old(287, 287), status({ held: true, state: "idle" }), false)).toBe("held");
    expect(updateState(old(287, 287), status({ state: "idle", queued: 0 }), false), "stopped").toBe("ask");
    expect(updateState(old(287, 0), status({ state: "no-engine", queued: 0 }), true)).toBe("plain");
  });

  it("says what the numbers rest on, also with no game rated again yet", () => {
    const line = (analyzed: number, o = old(287, 0)) => render(UpdateLine, { props: { analyzed, outdated: o } }).body.replace(/<!--.*?-->/g, "").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
    expect(line(20)).toBe("Based on 20 games. 287 older games use the previous rating. Update all, about 43 min");
    expect(line(0)).toBe("287 games use the previous rating. Update all, about 43 min");
    expect(line(1, old(1, 0))).toBe("Based on 1 game. 1 older game uses the previous rating. Update all, under a minute");
    expect(line(307, old(0, 0))).toBe("");
  });
});
