import { beforeEach, describe, expect, it } from "vitest";
import { loadPool, savePool } from "./ratingPool";

describe("the remembered rating pool", () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    globalThis.localStorage = {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
      removeItem: (k: string) => void store.delete(k),
      clear: () => store.clear(),
      key: () => null,
      length: 0,
    } as Storage;
  });

  it("is kept across a restart", () => {
    expect(loadPool("luft.games.ratingPool")).toBeNull();
    savePool("luft.games.ratingPool", "lichess|blitz");
    expect(loadPool("luft.games.ratingPool")).toBe("lichess|blitz");
    savePool("luft.insights.ratingPool", "pgn|");
    expect(loadPool("luft.insights.ratingPool")).toBe("pgn|");
  });

  it("ignores what is not a pool", () => {
    localStorage.setItem("luft.games.ratingPool", "{\"x\":1}");
    expect(loadPool("luft.games.ratingPool")).toBeNull();
  });
});
