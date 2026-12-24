import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { app, startAt } from "./app.svelte";

describe("start screen", () => {
  it("opens Play on the chosen platform", () => {
    expect(startAt("play-chesscom", { screen: "review", platform: "lichess" })).toEqual({ screen: "play", platform: "chesscom" });
    expect(startAt("play-lichess", null)).toEqual({ screen: "play", platform: "lichess" });
  });

  it("opens the last screen, never Settings, and Play without a record", () => {
    expect(startAt("last", { screen: "review", platform: "lichess" })).toEqual({ screen: "review", platform: "lichess" });
    expect(startAt("last", { screen: "settings", platform: "chesscom" })).toEqual({ screen: "play", platform: "chesscom" });
    expect(startAt("last", { screen: "nonsense", platform: 3 })).toEqual({ screen: "play", platform: "chesscom" });
    expect(startAt("last", null)).toEqual({ screen: "play", platform: "chesscom" });
  });
});

describe("a page of Play that cannot be reached", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    app.platform = "chesscom";
    app.pages = { chesscom: "shown", lichess: "shown" };
  });
  afterEach(() => vi.useRealTimers());

  it("shows our own page for that platform only, until the page arrives", () => {
    app.pageReachable({ platform: "chesscom", reachable: false });
    expect(app.pages).toEqual({ chesscom: "unreachable", lichess: "shown" });
    app.pageReachable({ platform: "chesscom", reachable: true });
    expect(app.pages.chesscom).toBe("shown");
  });

  it("tries again once per click and says so long enough to be seen", () => {
    const load = vi.fn(async () => {});
    app.pageReachable({ platform: "chesscom", reachable: false });
    app.tryAgain(load);
    app.tryAgain(load);
    expect(load).toHaveBeenCalledTimes(1);
    const home = vi.fn(async () => {});
    app.tryAgain(home);
    expect(home).toHaveBeenCalledTimes(1);
    app.pageReachable({ platform: "chesscom", reachable: false });
    expect(app.pages.chesscom).toBe("trying");
    vi.advanceTimersByTime(600);
    expect(app.pages.chesscom).toBe("unreachable");
  });

  it("never covers a page that arrived meanwhile", () => {
    app.pageReachable({ platform: "chesscom", reachable: false });
    app.tryAgain(async () => {});
    app.pageReachable({ platform: "chesscom", reachable: false });
    app.pageReachable({ platform: "chesscom", reachable: true });
    vi.advanceTimersByTime(600);
    expect(app.pages.chesscom).toBe("shown");
  });

  it("only reloads while the page is shown", () => {
    const load = vi.fn(async () => {});
    app.tryAgain(load);
    expect(load).toHaveBeenCalledTimes(1);
    expect(app.pages.chesscom).toBe("shown");
  });
});
