import { describe, expect, it } from "vitest";
import type { PuzzleItem } from "./ipc";
import { sentences } from "./explain";
import { m } from "./i18n";
import { filterable, groupThemes, isDue, isGone, matches, moveLabelAt, ordered, puzzleReason, resultOf, sanLine, sideOf, solutionTrade, THEME_GROUPS, themeName } from "./puzzles.svelte";

const base: PuzzleItem = {
  id: 1,
  source: "game",
  fen: "r3qrk1/pp3ppp/2pp4/2b1p3/P2nP3/1PNP1N2/2P2PP1/R2Q1RK1 b - - 0 11",
  solution: ["d4f3", "d1f3", "c5d4"],
  kind: "win",
  themes: ["deflection", "long"],
  phase: "middlegame",
  score: null,
  reason: null,
  last_move: null,
  game: null,
  attempts: 0,
  solved: 0,
  last_result: null,
  step: 0,
  due_at: null,
  retired: false,
  rating: null,
  source_url: null,
  external_id: null,
};

describe("puzzles", () => {
  it("writes the solution with move numbers from the position", () => {
    expect(sanLine(base.fen, base.solution)).toBe("11… Nxf3+ 12. Qxf3 Bd4");
    expect(moveLabelAt(base.fen)).toEqual({ number: 11, black: true });
    expect(sideOf(base.fen)).toBe("black");
  });

  it("filters by type, color, phase and theme", () => {
    const none = { kinds: [], colors: [], phases: [], theme: "" };
    expect(matches(base, none)).toBe(true);
    expect(matches(base, { ...none, kinds: ["hold"] })).toBe(false);
    expect(matches(base, { ...none, colors: ["black"], phases: ["middlegame"], theme: "deflection" })).toBe(true);
    expect(matches(base, { ...none, colors: ["white"] })).toBe(false);
  });

  it("puts due puzzles first, then new ones, then those not due yet", () => {
    const now = 1_000_000;
    const p = (id: number, attempts: number, due_at: number | null) => ({ ...base, id, attempts, due_at, step: attempts ? 1 : 0 });
    const list = [p(1, 1, now + 50), p(2, 0, null), p(3, 2, now - 10), p(4, 0, null), p(5, 1, now - 500), p(6, 1, null)];
    expect(ordered(list, now).map((x) => x.id)).toEqual([6, 5, 3, 2, 4, 1]);
    expect([isDue(list[0], now), isDue(list[1], now), isDue(list[5], now)]).toEqual([false, false, true]);
  });

  it("orders both sources together; a Lichess puzzle is shown once", () => {
    const now = 1_000_000;
    const p = (id: number, source: PuzzleItem["source"], attempts: number, due_at: number | null, retired = false) => ({ ...base, id, source, attempts, due_at, retired });
    // 3: a Lichess puzzle tried before (not retired by an older version): never due again.
    const list = [p(1, "lichess", 0, null), p(2, "game", 0, null), p(3, "lichess", 1, now - 5), p(4, "lichess", 1, null, true), p(5, "game", 1, now + 9), p(6, "game", 1, now - 5)];
    expect(ordered(list, now).map((x) => x.id)).toEqual([6, 2, 1, 5, 3, 4]);
    expect([isDue(list[2], now), isDue(list[3], now), isDue(list[5], now)]).toEqual([false, false, true]);
    expect([isGone(list[0], true), isGone(list[2], true), isGone(list[5], true)]).toEqual([false, true, false]);
  });

  it("does not repeat your own puzzles with the setting off", () => {
    const now = 1_000_000;
    const tried = { ...base, id: 1, attempts: 1, due_at: now - 5 };
    const fresh = { ...base, id: 2 };
    expect([isDue(tried, now, false), isGone(tried, false), isGone(fresh, false)]).toEqual([false, true, false]);
    expect(ordered([tried, fresh], now, false).map((x) => x.id)).toEqual([2, 1]);
  });

  it("tells a wrong move from help and a miss", () => {
    expect(resultOf(0, 0)).toBe("solved");
    expect(resultOf(0, 2)).toBe("mistake");
    expect(resultOf(1, 0)).toBe("hint");
    expect(resultOf(1, 3)).toBe("hint");
    expect(resultOf(2, 1)).toBe("failed");
  });

  it("names the material the solution takes, not the engine's later gains", () => {
    const fen = "r1bqk2r/pppp1ppp/2n2n2/2b1p3/4P3/2PPBP2/PP4PP/RN1QKBNR b KQkq - 0 5";
    const bishop = { piece: "bishop" as const, square: "e3", color: "white" as const };
    const p: PuzzleItem = {
      ...base,
      fen,
      solution: ["c5e3"],
      reason: {
        kind: "winsMaterial",
        amount: 9,
        trade: null,
        piece: bishop,
        motif: { kind: "hanging", piece: bishop, by: { piece: "bishop", square: "c5", color: "black" }, defended: false, moved: false },
        back: false,
        line: { from_ply: 9, san: ["Bxe3", "Qe2", "Bxg1"], uci: ["c5e3", "d1e2", "e3g1"], key: 0, motif: null },
      },
    };
    const reason = puzzleReason(p)!;
    const text = sentences([reason], "black", "great", null, { user: "black", fen: p.fen, uci: p.solution[0] })[0].segments.map((s) => s.text).join("");
    expect(text).toBe("Their bishop on e3 was unprotected, and this takes it.");
    // Taken back on the way: the knights cancel, the bishop stays.
    const line = solutionTrade("r4rk1/ppp2ppp/2Q2n2/3N4/3p4/4B3/PPP2PPP/R4RK1 b - - 0 15", ["f6d5", "c6d5", "d4e3"]);
    expect(line).toEqual({ won: [{ piece: "bishop", square: "e3", color: "white" }], gave: [] });
  });

  it("names every theme of the Lichess file and of our generator, in a group", () => {
    // The theme ids of the Lichess puzzle file (2026-12-01), and those only our generator gives.
    const lichess =
      "crushing hangingPiece long middlegame advantage endgame short mate mateIn1 oneMove rookEndgame fork mateIn2 operaMate pawnEndgame zugzwang exposedKing skewer veryLong discoveredAttack master sacrifice quietMove deflection kingsideAttack opening pin smotheredMate masterVsMaster superGM knightEndgame interference cornerMate defensiveMove queenEndgame advancedPawn attraction mateIn3 promotion clearance enPassant queensideAttack backRankMate attackingF2F7 trappedPiece intermezzo discoveredCheck bishopEndgame capturingDefender pillsburysMate swallowstailMate doubleCheck queenRookEndgame mateIn4 epauletteMate morphysMate equality hookMate arabianMate dovetailMate balestraMate vukovicMate triangleMate killBoxMate blindSwineMate anastasiaMate collinearMove xRayAttack mateIn5 doubleBishopMate castling bodenMate underPromotion".split(" ");
    const ours = ["threat", "pinBreaks"];
    const names = m.puzzles.themeNames as Record<string, string>;
    for (const t of [...lichess, ...ours]) expect(names[t], t).toBeTruthy();
    const grouped = Object.values(THEME_GROUPS).flat() as string[];
    expect([...lichess, ...ours].filter((t) => filterable(t) && !grouped.includes(t))).toEqual([]);
    expect(new Set(grouped).size).toBe(grouped.length);
    // A theme we do not know yet: its id in words, under "other".
    expect(themeName("newFancyTheme", names)).toBe("new fancy theme");
    const groups = groupThemes(["pin", "fork", "newFancyTheme", "bodenMate"], (t) => themeName(t, names));
    expect(groups).toEqual([
      { group: "motifs", themes: ["fork", "pin"] },
      { group: "mates", themes: ["bodenMate"] },
      { group: "other", themes: ["newFancyTheme"] },
    ]);
  });
});
