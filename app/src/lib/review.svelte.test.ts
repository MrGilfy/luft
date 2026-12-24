import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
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
    moveIdeas: vi.fn(() => Promise.resolve([])),
    coachPast: vi.fn(() => Promise.resolve({ said: {}, last: {} })),
    coachRemember: vi.fn(() => Promise.resolve(null)),
  },
}));

import { ipc } from "./ipc";
import MoveList from "../components/MoveList.svelte";
import ReviewMove from "../components/ReviewMove.svelte";
import ReviewOverview from "../components/ReviewOverview.svelte";
import { settings } from "./settings.svelte";
import { LEAD_MS, review } from "./review.svelte";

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
    expect(review.path().map((n) => n.san)).toEqual(["e4", "c5", "Nf3"]);
    review.backToGame();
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
    vi.useFakeTimers();
    try {
      // B: first the position before 2... Nc6, then 2... Bc5 is played.
      expect(review.showBest()).toBe(true);
      expect(review.leading).toBe(true);
      expect(review.current).toBe(main[2]);
      expect(review.line?.nodes.map((n) => n.san)).toEqual(["Bc5", "Bc4", "Nf6"]);
      expect(review.lineScore()).toEqual({ kind: "cp", value: 200 });
      vi.advanceTimersByTime(LEAD_MS);
      expect(review.leading).toBe(false);
      expect(review.current?.san).toBe("Bc5");
      expect(review.current?.main).toBe(false);
      review.next();
      expect(review.current?.san).toBe("Bc4");
      review.last();
      expect(review.current?.san).toBe("Nf6");
      expect(review.hasNext()).toBe(false);
      review.next();
      expect(review.current?.san).toBe("Nf6");
      review.first();
      expect(review.current).toBe(main[2]); // the line's start, still in the line
      expect(review.line).not.toBeNull();
      review.prev(); // and from there back to the game's move
      expect(review.current).toBe(main[3]);
      expect(review.line).toBeNull();
      // The line leaves no variation behind in the game.
      expect(main[2].children).toEqual([main[3]]);

      // Leaving during the lead: the first move is not played any more.
      review.showBest();
      review.backToGame();
      vi.advanceTimersByTime(LEAD_MS * 2);
      expect(review.current).toBe(main[3]);
      // Next during the lead plays it at once, and only once.
      review.showBest();
      review.next();
      expect(review.current?.san).toBe("Bc5");
      vi.advanceTimersByTime(LEAD_MS * 2);
      expect(review.current?.san).toBe("Bc5");
      review.play("f1", "c4"); // the line's next move on the board: the line goes on
      expect(review.lineIndex()).toBe(1);
      review.play("d7", "d6"); // another one: a variation of your own from there
      expect(review.line).toBeNull();
      expect(review.path().map((n) => n.san)).toEqual(["e4", "e5", "Nf3", "Bc5", "Bc4", "d6"]);
      review.deleteVariation();
      expect(review.current).toBe(main[2]);
      // Nothing better than the engine's own move to show.
      review.go(main[4]);
      expect(review.showBest()).toBe(false);
      expect(review.current).toBe(main[4]);
    } finally {
      vi.useRealTimers();
    }
  });

  describe("back from the best move's line", () => {
    const line = (pv: string[]) => [{ score: { kind: "cp" as const, value: 10 }, pv, depth: 20 }];
    const pv = ["f8c5", "f1c4", "g8f6", "e1g1", "e8g8", "d2d3", "d7d6", "c2c3"];
    /** Everything the review shows: the position, the panel's state and the move's panel itself. Only
     *  which button is the main one may differ: once the best move was seen it is the next mistake. */
    const shown = () => ({
      node: review.current, fen: review.current?.fen, line: review.line, leading: review.leading, tab: review.tab, started: review.started,
      cls: review.moveReview(review.current)?.class, atOnce: review.bestAtOnce, panel: render(ReviewMove).body.replace("btn md primary", "btn md"),
    });

    beforeEach(async () => {
      vi.useFakeTimers();
      vi.mocked(ipc.gameReview).mockResolvedValue({
        analysis_id: 1, status: "done", lines: [line(["e2e4"]), line(["e7e5"]), line(["g1f3"]), line(pv), line(["f1c4"])],
        review: {
          moves: ITALIAN.map((_, i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", best_uci: "f8c5", class: i === 3 ? "mistake" : "best", is_key_moment: i === 3 })) as never,
          players: [], middlegame_ply: null, endgame_ply: null,
        },
      } as never);
      await review.open(1);
      review.reviewAt(review.mainline()[3]);
    });
    afterEach(() => {
      vi.useRealTimers();
      vi.mocked(ipc.gameReview).mockResolvedValue(null as never);
    });

    const further = () => {
      review.next();
      review.next();
    };
    const button = () => review.backToGame();
    const esc = () => expect(review.escape()).toBe(true);
    const ways: [string, () => void, () => void][] = [
      ["the button", () => {}, button],
      ["Esc", () => {}, esc],
      ["the button in the middle of the line", further, button],
      ["Esc in the middle of the line", further, esc],
    ];
    it.each(ways)("shows by %s exactly what was there before", (_, go, close) => {
      const before = shown();
      expect(before.panel).toContain("Show best move");
      expect(before.panel).not.toMatch(/best-now/);
      for (let round = 0; round < 2; round++) {
        // Every time from its start: the position before the move, then the best move.
        expect(review.showBest()).toBe(true);
        expect(review.current).toBe(before.node?.parent);
        vi.advanceTimersByTime(LEAD_MS);
        expect(review.lineIndex()).toBe(0);
        go();
        expect(shown().panel).not.toBe(before.panel);
        close();
        vi.advanceTimersByTime(LEAD_MS * 2);
        expect(shown()).toEqual(before);
      }
      // Nor is anything left after stepping away and back.
      review.next();
      review.prev();
      expect(shown()).toEqual(before);
    });

    it.each([["the button", button], ["Esc", esc]])("leads by %s to the move the line was opened from, also after moves of your own in it", (_, close) => {
      for (const tab of ["review", "analysis"] as const) {
        review.tab = tab;
        const before = shown();
        review.showBest();
        vi.advanceTimersByTime(LEAD_MS); // 2... Bc5 instead of 2... Nc6
        review.play("d2", "d4");
        expect(review.line).toBeNull();
        review.play("c5", "d4");
        expect(review.path().map((n) => n.san)).toEqual(["e4", "e5", "Nf3", "Bc5", "d4", "Bxd4"]);
        review.prev(); // steps within the variation, and the other tab, change nothing about it
        review.tab = tab === "review" ? "analysis" : "review";
        close();
        expect(shown()).toEqual(before);
      }
    });

    it.each([["the button", button], ["Esc", esc]])("leads by %s to where you began with a move of your own", (_, close) => {
      for (const tab of ["review", "analysis"] as const) {
        review.tab = tab;
        const before = shown();
        review.play("f1", "c4");
        review.play("f8", "c5"); // the game's own moves: still the game
        expect(review.current?.main).toBe(true);
        review.reviewAt(before.node);
        review.tab = tab;
        review.play("d2", "d4");
        review.play("e5", "d4");
        expect(review.variationStart()?.san).toBe("d4");
        review.tab = tab === "review" ? "analysis" : "review";
        close();
        expect(shown()).toEqual(before);
      }
    });

    it("leads from a variation picked in the move list to where it branched off", () => {
      const main = review.mainline();
      review.play("d2", "d4");
      const d4 = review.current;
      review.go(main[0]);
      review.play("c7", "c5");
      review.go(d4); // another variation than the one begun
      review.backToGame();
      expect(review.current).toBe(main[3]);
    });

    it("returns to the Analysis tab when the line was opened there", () => {
      review.toSummary();
      review.tab = "analysis";
      const before = shown();
      review.showBest();
      expect(review.tab).toBe("review");
      review.showBest(); // again from within the line
      esc();
      expect(shown()).toEqual(before);
      expect(review.escape()).toBe(false); // nothing left to end
      review.showBest();
      review.toSummary();
      expect([review.tab, review.started]).toEqual(["review", false]);
    });

    it("has one main button: the best move at a mistake, then the next mistake", async () => {
      const main = review.mainline();
      const primary = () => /btn md primary[^>]*>Show best move/.test(render(ReviewMove).body);
      expect([review.askBest(), primary()]).toEqual([true, true]);
      review.showBest();
      expect(review.askBest()).toBe(false);
      review.backToGame();
      expect([review.askBest(), primary()]).toEqual([false, false]);
      expect(render(ReviewMove).body).toContain("Show best move"); // still there, only quieter
      review.reviewAt(main[4]); // not a mistake
      expect(review.askBest()).toBe(false);
      await review.open(1); // opened again, it is asked again
      review.reviewAt(review.mainline()[3]);
      expect(review.askBest()).toBe(true);
      const was = settings.value.review.best_move;
      settings.value.review.best_move = "now"; // named already: nothing to ask
      try {
        expect(review.askBest()).toBe(false);
      } finally {
        settings.value.review.best_move = was;
      }
    });

    it("gives the plain reason without a coach's sentence, only where it explains the mistake", () => {
      const at = review.mainline()[3];
      const facts = vi.spyOn(review, "facts");
      const loses = { kind: "losesMaterial", already: false, cp: 300, line: null };
      try {
        facts.mockReturnValue([{ kind: "missedMate", mate_in: 2, line: null }] as never);
        expect(review.plain(at).length).toBeGreaterThan(0);
        expect(review.plain(at).every((s) => !s.coach)).toBe(true);
        facts.mockReturnValue([{ ...loses, already: true }, { kind: "evaluation" }] as never);
        expect(review.plain(at)).toEqual([]); // lost before the move, or only the bare evaluation
        facts.mockReturnValue([{ kind: "missedMate", mate_in: 2, line: null }] as never);
        expect(review.plain(review.mainline()[4])).toEqual([]); // a good move needs no reason
      } finally {
        facts.mockRestore();
      }
    });

    it("lists the whole game under the move, with a mistake's badge and the current move marked", () => {
      const body = render(MoveList).body;
      expect([...body.matchAll(/class="san">([^<]+)</g)].map((x) => x[1])).toEqual(ITALIAN.map(([san]) => san));
      expect(body.match(/aria-current="true"/g)).toHaveLength(1);
      expect(body).toMatch(/aria-current="true"[^>]*><span class="san">Nc6<\/span>.*?badge/);
      expect(render(ReviewMove).body).toContain('class="ml"');
    });

    it("shows accuracy and classes, then the key moments, all of it open", () => {
      review.toSummary();
      const body = render(ReviewOverview).body;
      const at = ["Accuracy", "Brilliant", "Blunder", "Key moments", "2… Nc6"].map((x) => body.indexOf(x));
      expect(at.filter((x) => x < 0)).toEqual([]);
      expect(at).toEqual([...at].sort((a, b) => a - b));
      expect(body).not.toContain("<details");
      expect(body).toMatch(/class="moment theirs"/); // you are White: Black's mistake, with the name
    });

    it("names the best move by itself only with the setting Right away", () => {
      const was = settings.value.review.best_move;
      settings.value.review.best_move = "now";
      try {
        expect(render(ReviewMove).body).toMatch(/best-now.*Bc5/);
        // The move is named already: the button offers its line, not the move.
        expect(render(ReviewMove).body).toContain("Show its line");
        expect(render(ReviewMove).body).not.toContain("Show best move");
      } finally {
        settings.value.review.best_move = was;
      }
    });
  });

  it("numbers the move list of a game that begins with Black", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail([["e5", "e7e5", null], ["Nf3", "g1f3", null], ["Nc6", "b8c6", null]], {}, "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"));
    await review.open(1);
    const body = render(MoveList).body;
    expect([...body.matchAll(/class="no num">(\d+)</g)].map((x) => x[1])).toEqual(["1", "2"]);
    expect(body.indexOf(">e5<")).toBeLessThan(body.indexOf(">Nf3<"));
  });

  it("adds the moves found since to a short better line on the board", async () => {
    const stored = vi.mocked(ipc.gameReview).getMockImplementation();
    const move = (ply: number, cls: string, best: string) => ({ ply, color: ply % 2 ? "white" : "black", best_uci: best, class: cls });
    const line = (pv: string[]) => [{ score: { kind: "cp" as const, value: 10 }, pv, depth: 20 }];
    vi.mocked(ipc.gameReview).mockResolvedValue({
      analysis_id: 1, status: "done",
      lines: [line(["d2d4"]), line(["e7e5"])],
      review: { moves: [move(1, "excellent", "d2d4")] as never, players: [], middlegame_ply: null, endgame_ply: null },
    } as never);
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    vi.mocked(ipc.betterLine).mockClear();
    vi.mocked(ipc.betterLine).mockResolvedValue(["d2d4", "d7d5", "c2c4"]);
    await review.open(1);
    review.startReview();
    expect(ipc.betterLine).not.toHaveBeenCalled(); // only once an Excellent move's line is asked for
    review.showBest();
    expect(review.line?.nodes).toHaveLength(1);
    const first = review.line?.nodes[0];
    await vi.waitFor(() => expect(review.line?.nodes.map((n) => n.san)).toEqual(["d4", "d5", "c4"]));
    expect(review.line?.nodes[0]).toBe(first);
    review.backToGame();
    vi.mocked(ipc.gameReview).mockReset();
    if (stored) vi.mocked(ipc.gameReview).mockImplementation(stored);
    else vi.mocked(ipc.gameReview).mockResolvedValue(null);
  });

  it("plays an explanation's line from its first move, beside the game's own moves", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
    const main = review.mainline();
    review.go(main[2]);
    // The reply line after 2. Nf3 starts like the game (2... Nc6 3. Bc4), then leaves it (3... Nf6).
    const line = { from_ply: 4, san: ["Nc6", "Bc4", "Nf6"], uci: ["b8c6", "f1c4", "g8f6"], key: 2, motif: null };
    review.showFactLine(main[2], line); // it starts at the move on the board: played at once
    expect(review.leading).toBe(false);
    expect(review.current?.san).toBe("Nc6");
    expect(review.current?.main).toBe(false);
    expect(review.line?.key).toBe(2);
    expect(review.line?.source).toBe(line);
    expect(review.anchorPly()).toBe(3);
    review.last();
    expect(review.current?.san).toBe("Nf6");
    review.first(); // a reply line starts at the move it explains: back in the game
    expect(review.current).toBe(main[2]);
    expect(review.line).toBeNull();
    review.showFactLine(main[2], line);
    review.go(main[5]); // anywhere else in the game: the line is over
    expect(review.line).toBeNull();
  });

  it("starts a line with or instead of the move before it", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
    const main = review.mainline();
    for (const uci of [["f1c4"], ["g1f3", "b8c6", "f1c4"]]) {
      review.go(main[2]);
      review.showFactLine(main[2], { from_ply: 3, san: [], uci, key: 0, motif: null });
      expect(review.current).toBe(main[1]);
      expect(review.leading).toBe(true);
      review.next();
      expect(review.current?.uci).toBe(uci[0]);
      expect(review.current?.main).toBe(false);
      review.backToGame();
      expect(review.current).toBe(main[2]);
    }
  });

  it("keeps a line after the last move out of the game", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    await review.open(1);
    const main = review.mainline();
    review.showFactLine(main[6], { from_ply: 8, san: ["Nf6"], uci: ["g8f6"], key: 0, motif: null });
    expect(review.current?.san).toBe("Nf6");
    review.backToGame();
    expect(review.hasNext()).toBe(false);
    review.play("g8", "f6"); // a variation of your own there is not part of the game either
    expect(review.mainline()).toHaveLength(7);
  });
});

describe("the coach's lines are kept with the game", () => {
  // 1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O: castling is what the coach speaks about.
  const cp = (value: number) => [{ score: { kind: "cp" as const, value }, pv: ["a2a3"], depth: 20 }];
  const castles = { ply: 7, played: { uci: "e1g1", develops: null, ideas: [{ kind: "castles" as const, long: false, again: false }], threatensMate: false }, best: null, reply: null };
  const stored = {
    analysis_id: 1, status: "done" as const, lines: Array.from({ length: 8 }, () => cp(10)),
    review: {
      moves: ITALIAN.map((_, i) => ({ ply: i + 1, color: i % 2 ? ("black" as const) : ("white" as const), best_uci: null, ep_before: 0.5, ep_after: 0.5, ep_loss: 0, class: i === 6 ? ("best" as const) : ("book" as const), is_only_move: false, is_key_moment: false, accuracy: 100, phase: "opening" })),
      players: [], middlegame_ply: null, endgame_ply: null,
    },
  };
  const voice = settings.value.review.voice;

  beforeEach(() => {
    settings.value.review.voice = "burl";
    vi.mocked(ipc.gameDetail).mockResolvedValue(detail(ITALIAN));
    vi.mocked(ipc.gameReview).mockResolvedValue(stored as never);
    vi.mocked(ipc.moveIdeas).mockResolvedValue([castles]);
    vi.mocked(ipc.coachRemember).mockClear();
  });
  afterEach(() => {
    settings.value.review.voice = voice;
    vi.mocked(ipc.gameReview).mockResolvedValue(null as never);
    vi.mocked(ipc.moveIdeas).mockResolvedValue([]);
    vi.mocked(ipc.coachPast).mockResolvedValue({ said: {}, last: {} });
  });

  const words = () => review.said(review.mainline()[6]).map((s) => s.segments.map((x) => x.text).join("")).join(" ");
  const open = async () => {
    await review.open(1);
    await vi.waitFor(() => expect(words()).not.toBe(""));
  };

  it("sends what was said once, and says it again when the game is opened again", async () => {
    await open();
    const said = words();
    review.rememberCoach();
    review.rememberCoach();
    expect(ipc.coachRemember).toHaveBeenCalledTimes(1);
    const [id, coach, lines] = vi.mocked(ipc.coachRemember).mock.calls[0];
    expect([id, coach, Object.keys(lines)]).toEqual([1, "burl", ["7"]]);
    // Stepping through the game changes nothing.
    review.first();
    review.last();
    expect(words()).toBe(said);
    // Opened again after other games took other lines.
    vi.mocked(ipc.coachPast).mockResolvedValue({ said: lines, last: { [lines[7][0]]: 90 } });
    await open();
    expect(words()).toBe(said);
    review.rememberCoach();
    expect(ipc.coachRemember).toHaveBeenCalledTimes(1);
  });

  it("keeps nothing without a coach", async () => {
    settings.value.review.voice = "standard";
    await review.open(1);
    await vi.waitFor(() => expect(ipc.moveIdeas).toHaveBeenCalled());
    review.rememberCoach();
    expect(ipc.coachRemember).not.toHaveBeenCalled();
  });
});
