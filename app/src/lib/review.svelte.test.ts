import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GameDetail, GameRow } from "./ipc";

const liveAnalyse = vi.fn(() => Promise.resolve(null));
vi.mock("./ipc", () => ({
  inApp: false,
  ipc: {
    gameDetail: vi.fn(),
    gameReview: vi.fn(() => Promise.resolve(null)),
    analysisPrefer: vi.fn(() => Promise.resolve(null)),
    onAnalysisDone: vi.fn(() => Promise.resolve(() => {})),
    liveAnalyse: (...args: unknown[]) => liveAnalyse(...(args as [])),
    liveStop: vi.fn(() => Promise.resolve(null)),
    onLive: vi.fn(() => Promise.resolve(() => {})),
    onAnalysisPosition: vi.fn(() => Promise.resolve(() => {})),
    betterLine: vi.fn(() => Promise.resolve(null)),
    explainMoves: vi.fn(() => Promise.resolve([])),
  },
}));

import { ipc } from "./ipc";
import { review } from "./review.svelte";

function detail(moves: [string, string, number | null][], extra: Partial<GameRow> = {}, initial_fen: string | null = null): GameDetail {
  const player = { name: "x", rating_before: null, rating_after: null, rating_before_estimated: false };
  return {
    game: {
      id: 1, source: "lichess", url: null, variant: "standard", rated: true, time_class: "blitz", time_control: "180+0",
      base_s: 180, increment_s: 0, days_per_turn: null, white: player, black: player, user_color: "white", outcome: "win",
      result: "1-0", termination: "resignation", eco: null, opening_name: null, played_at: 0, date_precision: "time",
      ply_count: moves.length, analysis: null, user_accuracy: null, vs_computer: false, ...extra,
    },
    pgn: "",
    initial_fen,
    started_at: 0,
    ended_at: null,
    moves: moves.map(([san, uci, clock_ms]) => ({ san, uci, clock_ms })),
  };
}

const ITALIAN: [string, string, number | null][] = [
  ["e4", "e2e4", 180000], ["e5", "e7e5", 179000], ["Nf3", "g1f3", 175000], ["Nc6", "b8c6", 170000],
  ["Bc4", "f1c4", 172000], ["Bc5", "f8c5", 168000], ["O-O", "e1g1", 171000],
];

describe("review tree", () => {
  beforeEach(async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
  });

  it("builds the main line and steps through it", () => {
    expect(review.mainline().map((n) => n.san)).toEqual(["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "O-O"]);
    // The summary shows the final position; "Start review" begins at the first move.
    expect(review.started).toBe(false);
    expect(review.current?.ply).toBe(7);
    review.startReview();
    expect(review.started).toBe(true);
    expect(review.current?.san).toBe("e4");
    review.toSummary();
    expect(review.started).toBe(false);
    expect(review.current?.san).toBe("e4");
    review.first();
    expect(review.current?.ply).toBe(0);
    review.last();
    expect(review.current?.san).toBe("O-O");
    expect(review.current?.uci).toBe("e1g1");
    review.prev();
    expect(review.current?.san).toBe("Bc5");
    review.first();
    expect(review.current?.ply).toBe(0);
  });

  it("plays variations, follows existing moves and deletes variations", () => {
    review.first();
    review.next(); // 1. e4
    review.play("c7", "c5"); // 1... c5: a variation
    expect(review.current?.main).toBe(false);
    expect(review.current?.san).toBe("c5");
    expect(review.variationStart()?.san).toBe("c5");
    review.play("g1", "f3");
    expect(review.line().map((n) => n.san)).toEqual(["e4", "c5", "Nf3"]);
    review.backToMainline();
    expect(review.current?.san).toBe("e4");
    review.play("e7", "e5"); // the game move: no new variation
    expect(review.current?.main).toBe(true);
    review.prev();
    review.go(review.current?.children[1]); // back into 1... c5
    review.deleteVariation();
    expect(review.current?.san).toBe("e4");
    expect(review.current?.children).toHaveLength(1);
  });

  it("converts castling for the engine and ignores illegal moves", () => {
    review.go(review.mainline()[5]); // after 3... Bc5, White to move
    review.play("e1", "h1"); // king onto the rook: chessground's castling gesture
    expect(review.current?.uci).toBe("e1g1");
    expect(review.current?.main).toBe(true);
    const before = review.current;
    review.play("a1", "a8");
    expect(review.current).toBe(before);
  });

  it("reports the clocks at the current move", () => {
    review.go(review.mainline()[3]); // after 2... Nc6
    expect(review.clocks()).toEqual({ white: 175000, black: 170000 });
    review.first();
    expect(review.clocks()).toEqual({ white: null, black: null });
  });

  it("starts the live engine with the moves from the start position", () => {
    liveAnalyse.mockClear();
    review.setEngine(true);
    review.go(review.mainline()[1]);
    const args = liveAnalyse.mock.calls.at(-1) as unknown as [number, string | null, string[], number, boolean];
    expect(args[1]).toBeNull();
    expect(args[2]).toEqual(["e2e4", "e7e5"]);
    expect(args[3]).toBe(3);
    review.setEngine(false);
  });

  it("handles a start position with Black to move", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail([["Kd7", "e8d7", null]], {}, "4k3/8/8/8/4P3/8/8/4K3 b - - 0 12"));
    await review.open(2);
    review.next();
    expect(review.current?.san).toBe("Kd7");
    expect(review.turn()).toBe("white");
  });

  it("reads the stored review: classes, evaluations, next mistake, better line", async () => {
    const line = (cp: number, pv: string[]) => [{ score: { kind: "cp" as const, value: cp }, pv, depth: 20 }];
    const move = (ply: number, cls: string, best: string) => ({
      ply, color: ply % 2 ? "white" : "black", best_uci: best, ep_before: 0.5, ep_after: 0.4, ep_loss: 0.1,
      class: cls, is_only_move: false, is_key_moment: false, accuracy: 80, phase: "opening",
    });
    vi.mocked(ipc.gameReview).mockResolvedValue({
      analysis_id: 1,
      status: "done",
      lines: [line(30, ["e2e4"]), line(-30, ["e7e5"]), line(40, ["g1f3"]), line(-200, ["f8c5", "f1c4"]), line(-30, ["f1c4"]), line(30, ["f8c5"]), line(-20, ["e1g1"]), line(20, ["g8f6"])],
      review: {
        moves: [
          move(1, "book", "e2e4"), move(2, "book", "e7e5"), move(3, "best", "g1f3"), move(4, "mistake", "f8c5"),
          move(5, "best", "f1c4"), move(6, "best", "f8c5"), move(7, "best", "e1g1"),
        ] as never,
        players: [],
        middlegame_ply: null,
        endgame_ply: null,
      },
    } as never);
    // The user plays Black here, so Black's mistake is the user's.
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN, { user_color: "black" }));
    vi.mocked(ipc.betterLine).mockResolvedValue(["f8c5", "f1c4", "g8f6"]);
    await review.open(1);
    const main = review.mainline();
    review.first();
    expect(review.moveReview(main[3])?.class).toBe("mistake");
    expect(review.moveReview(review.root)).toBeNull();
    // After 2. Nf3 (ply 3) Black is to move; the stored -200 is Black's view: +2.0 for White.
    expect(review.evalAt(main[2])).toEqual({ kind: "cp", value: 200 });
    // After 1. e4 Black is to move: -30 for Black is +30 for White.
    expect(review.evalAt(main[0])).toEqual({ kind: "cp", value: 30 });
    expect(review.hasNextMistake()).toBe(true);
    review.nextMistake();
    expect(review.current).toBe(main[3]);
    expect(review.started).toBe(true);
    expect(review.hasNextMistake()).toBe(false);
    // The stored line is short, so the full line is fetched once.
    await vi.waitFor(() => expect(review.betterLines[4]).toEqual(["f8c5", "f1c4", "g8f6"]));
    expect(ipc.betterLine).toHaveBeenCalledWith(1, 4);
    expect(review.betterLineNodes(main[3]).map((n) => n.san)).toEqual(["Bc5", "Bc4", "Nf6"]);
    review.showBetterLine(); // instead of 2... Nc6: 2... Bc5 3. Bc4, starting at the first move
    expect(review.current?.main).toBe(false);
    expect(review.current?.san).toBe("Bc5");
    expect(review.betterFor).toBe(main[3]);
    review.next();
    expect(review.current?.san).toBe("Bc4");
    review.showBetterLine(0); // a click on the first move of the line
    expect(review.current?.san).toBe("Bc5");
    review.go(main[3]); // back to the game
    expect(review.betterFor).toBeNull();
  });

  it("follows an explanation line, also where it is the game's own continuation", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
    const main = review.mainline();
    // The reply line after 2. Nf3 starts like the game (2... Nc6 3. Bc4), then leaves it (3... Nf6).
    const line = { from_ply: 4, san: ["Nc6", "Bc4", "Nf6"], uci: ["b8c6", "f1c4", "g8f6"], key: 2, motif: null };
    review.showFactLine(main[2], line, 0);
    expect(review.current).toBe(main[3]);
    expect(review.onFactLine()).toBe(true);
    expect(review.anchorPly()).toBe(3);
    review.next();
    expect(review.current).toBe(main[4]);
    review.next(); // the line goes on with 3... Nf6, not the game's 3... Bc5
    expect(review.current?.san).toBe("Nf6");
    expect(review.current?.main).toBe(false);
    review.prev();
    review.prev();
    review.prev(); // back from the first move of the line: the move it explains
    expect(review.current).toBe(main[2]);
    expect(review.factLine).toBeNull();
    // A line instead of the move (the better line) starts before it.
    review.showFactLine(main[2], { from_ply: 3, san: ["Bc4"], uci: ["f1c4"], key: 0, motif: null }, 0);
    expect(review.current?.parent).toBe(main[1]);
    expect(review.current?.san).toBe("Bc4");
  });

  it("shows a line that starts with the move itself as the line after it", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
    const main = review.mainline();
    // Why 2. Nf3 works: Nf3 Nc6 Bc4 (from the move itself).
    const line = { from_ply: 3, san: ["Nf3", "Nc6", "Bc4"], uci: ["g1f3", "b8c6", "f1c4"], key: 2, motif: null };
    review.showFactLine(main[2], line, 0); // the move itself: just the move
    expect(review.current).toBe(main[2]);
    expect(review.factLine).toBeNull();
    review.showFactLine(main[2], line, 2);
    expect(review.current).toBe(main[4]);
    expect(review.factLine?.line.from_ply).toBe(4);
    expect(review.factLine?.line.key).toBe(1);
    expect(review.factLine?.source).toBe(line);
    review.go(main[2]); // back to the move: the line view ends
    expect(review.factLine).toBeNull();
  });
});
