import { describe, expect, it } from "vitest";
import { startAt } from "./app.svelte";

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
