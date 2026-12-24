import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import type { DrawReason, GameDetail, ReviewPlayStep } from "./ipc";

const step = vi.fn<(...args: unknown[]) => Promise<ReviewPlayStep | null>>();
const look = vi.fn<(...args: unknown[]) => Promise<string | null>>();
const stop = vi.fn(() => Promise.resolve(null));
vi.mock("./ipc", () => ({
  inApp: false,
  ipc: {
    gameDetail: vi.fn(),
    gameReview: vi.fn(),
    analysisPrefer: vi.fn(() => Promise.resolve(null)),
    liveStop: vi.fn(() => Promise.resolve(null)),
    betterLine: vi.fn(() => Promise.resolve(null)),
    explainMoves: vi.fn(() => Promise.resolve([])),
    moveIdeas: vi.fn(() => Promise.resolve([])),
    coachPast: vi.fn(() => Promise.resolve({ said: {}, last: {} })),
    coachRemember: vi.fn(() => Promise.resolve(null)),
    playFullscreen: vi.fn(() => Promise.resolve(null)),
    reviewPlayOn: (...args: unknown[]) => step(...args),
    reviewPlayOnLook: (...args: unknown[]) => look(...args),
    reviewPlayOnStop: () => stop(),
  },
}));

import PlayOn from "../components/PlayOn.svelte";
import ReviewMove from "../components/ReviewMove.svelte";
import Review from "../screens/Review.svelte";
import { app } from "./app.svelte";
import { engine } from "./engine.svelte";
import { ipc } from "./ipc";
import { BACK_MS, MOVES, goalOf, playOn, reached, REPLY_MS } from "./playOn.svelte";
import { LEAD_MS, review } from "./review.svelte";
import { settings } from "./settings.svelte";

const GAME: [string, string][] = [["e4", "e2e4"], ["e5", "e7e5"], ["Nf3", "g1f3"], ["Nc6", "b8c6"], ["h3", "h2h3"], ["d6", "d7d6"]];
/** Your eight moves after 3. d4 and Stockfish's answers. */
const MINE = ["f3d4", "d1d4", "b1c3", "f1c4", "e1g1", "c1f4", "a2a3", "f1e1"];
const THEIRS = ["e5d4", "c6d4", "d7d6", "g8f6", "f8e7", "e8g8", "a7a6", "b7b6"];

const player = { name: "x", rating_before: null, rating_after: null, rating_before_estimated: false };
const detail = { game: { id: 1, source: "file", variant: "standard", white: player, black: player, user_color: "white", result: "1-0", outcome: "win", played_at: 0, date_precision: "day" }, pgn: "", initial_fen: null, moves: GAME.map(([san, uci]) => ({ san, uci, clock_ms: null })) } as unknown as GameDetail;

/** The review of the game: 3. h3 rated `cls`, with `ep` expected points before it. */
function stored(cls = "mistake", ep = 0.75, cp = 250) {
  const line = (pv: string[], value = 20) => [{ score: { kind: "cp", value }, pv, depth: 20 }];
  return {
    analysis_id: 1, status: "done",
    lines: GAME.map((_, i) => (i === 4 ? line(["d2d4", "e5d4", "f3d4", "c6d4", "d1d4", "d7d6", "b1c3", "g8f6"], cp) : line([GAME[i][1]]))),
    review: { moves: GAME.map((_, i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", best_uci: i === 4 ? "d2d4" : GAME[i][1], ep_before: i === 4 ? ep : 0.5, ep_after: 0.5, ep_loss: 0, class: i === 4 ? cls : "best", phase: "opening" })), players: [], middlegame_ply: null, endgame_ply: null },
  } as never;
}

const good = (i: number, ep = 0.75, loss = 0): ReviewPlayStep => ({
  judged: { class: loss > 0.05 ? "inaccuracy" : "best", taken_back: false, loss, ep, facts: [], ideas: null, line: [] },
  best: null, score: { kind: "cp", value: 250 }, ep, reply: THEIRS[i] ?? null, over: null,
});
/** 4. Qe2 taken back: nothing sure, or a lost piece. */
const bad = (facts: unknown[] = [{ kind: "evalSwing", best: { kind: "cp", value: 250 }, played: { kind: "cp", value: -50 } }], line = ["d7d6"]): ReviewPlayStep => ({
  judged: { class: "blunder", taken_back: true, loss: 0.3, ep: 0.45, facts, ideas: null, line } as never,
  best: "f3d4", score: null, ep: null, reply: null, over: null,
});

const flush = () => vi.advanceTimersByTimeAsync(0);
/** Starts and waits for Stockfish's first answer. */
async function begin() {
  step.mockResolvedValueOnce({ judged: null, best: null, score: { kind: "cp", value: 250 }, ep: 0.75, reply: THEIRS[0], over: null });
  expect(playOn.start()).toBe(true);
  await vi.advanceTimersByTimeAsync(REPLY_MS);
}
async function play(uci: string, answer: ReviewPlayStep) {
  step.mockResolvedValueOnce(answer);
  playOn.play(uci.slice(0, 2), uci.slice(2, 4));
  await vi.advanceTimersByTimeAsync(REPLY_MS);
}
const text = () => render(PlayOn).body.replace(/<!--.*?-->/g, "").replace(/<svg.*?<\/svg>/gs, "").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();

async function openBest(review_ = stored()) {
  vi.mocked(ipc.gameReview).mockResolvedValue(review_);
  await review.open(1);
  await flush();
  review.reviewAt(review.mainline()[4]);
  review.showBest();
  vi.advanceTimersByTime(LEAD_MS);
}

beforeEach(async () => {
  vi.useFakeTimers();
  vi.mocked(ipc.gameDetail).mockResolvedValue(detail);
  step.mockReset();
  look.mockReset();
  look.mockResolvedValue("f3d4");
  stop.mockClear();
  settings.value.review.voice = "standard";
  vi.spyOn(engine, "missing", "get").mockReturnValue(false);
  app.go("review");
  await openBest();
});
afterEach(() => {
  playOn.stop();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("where the button is", () => {
  const button = () => /Play on from here/.test(render(ReviewMove).body);

  it("shows with the better move on the board after your Mistake, Miss or Blunder", async () => {
    for (const cls of ["mistake", "miss", "blunder"]) {
      await openBest(stored(cls));
      expect(button()).toBe(true);
    }
    for (const cls of ["inaccuracy", "good", "excellent"]) {
      await openBest(stored(cls));
      expect(review.line?.kind).toBe("best");
      expect(button()).toBe(false);
    }
  });

  it("is only on the better move itself, not before it, not further along the line", () => {
    review.step(1);
    expect(button()).toBe(false);
    review.step(0);
    expect(button()).toBe(true);
    review.backToGame();
    expect(button()).toBe(false);
    expect(playOn.start()).toBe(false);
  });

  it("is not there for your opponent's mistakes or without knowing your side", async () => {
    vi.mocked(ipc.gameDetail).mockResolvedValue({ ...detail, game: { ...detail.game, user_color: "black" } });
    await openBest();
    expect(button()).toBe(false);
    vi.mocked(ipc.gameDetail).mockResolvedValue({ ...detail, game: { ...detail.game, user_color: null } });
    await openBest();
    expect(button()).toBe(false);
  });

  it("is not there while Play is open, and nothing starts", () => {
    app.playOn("chesscom");
    expect(button()).toBe(false);
    expect(playOn.start()).toBe(false);
    expect(step).not.toHaveBeenCalled();
    app.go("review");
    expect(button()).toBe(true);
  });

  it("is not there when the position is lost after the best move too, or without an engine", async () => {
    await openBest(stored("mistake", 0.24, -350));
    expect(button()).toBe(false);
    await openBest(stored("mistake", 0.35, -400));
    expect(button()).toBe(false);
    await openBest();
    vi.spyOn(engine, "missing", "get").mockReturnValue(true);
    expect(button()).toBe(false);
  });

  it("is not there when the better move draws by the third time the same position", async () => {
    // The knights go out and back twice: 4… Ng8 brings the start up for the third time.
    const round: [string, string][] = [["Nf3", "g1f3"], ["Nf6", "g8f6"], ["Ng1", "f3g1"], ["Ng8", "f6g8"], ["Nf3", "g1f3"], ["Nf6", "g8f6"], ["Ng1", "f3g1"], ["d5", "d7d5"]];
    vi.mocked(ipc.gameDetail).mockResolvedValue({ ...detail, game: { ...detail.game, user_color: "black" }, moves: round.map(([san, uci]) => ({ san, uci, clock_ms: null })) });
    const line = (pv: string[]) => [{ score: { kind: "cp", value: 0 }, pv, depth: 20 }];
    const rated = (best: string) => ({
      analysis_id: 1, status: "done", lines: round.map(([, uci], i) => line(i === 7 ? [best] : [uci])),
      review: { moves: round.map(([, uci], i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", best_uci: i === 7 ? best : uci, ep_before: 0.5, ep_after: 0.3, ep_loss: 0, class: i === 7 ? "mistake" : "best", phase: "opening" })), players: [], middlegame_ply: null, endgame_ply: null },
    }) as never;
    for (const [best, there] of [["f6g8", false], ["e7e6", true]] as const) {
      vi.mocked(ipc.gameReview).mockResolvedValue(rated(best));
      await review.open(1);
      await flush();
      review.reviewAt(review.mainline()[7]);
      review.showBest();
      vi.advanceTimersByTime(LEAD_MS);
      expect(review.line?.nodes[0].uci).toBe(best);
      expect(button()).toBe(there);
    }
  });

  it("names the goal by where you stand", async () => {
    expect(render(ReviewMove).body).toContain("Keep your advantage for 8 moves");
    await openBest(stored("mistake", 0.5, 0));
    expect(render(ReviewMove).body).toContain("Keep it level for 8 moves");
    await openBest(stored("mistake", 0.35, -150));
    expect(render(ReviewMove).body).toContain("Don't let it get worse for 8 moves");
  });
});

describe("the limits", () => {
  it("sets the goal", () => {
    expect([1, 0.6, 0.59, 0.4, 0.39, 0.25, 0.24].map((ep) => goalOf(ep, null))).toEqual(["keep", "keep", "level", "level", "hold", "hold", null]);
    expect(goalOf(0.3, { kind: "mate", value: -9 })).toBeNull();
  });

  it("keeps an advantage with at most 20 points less and at least 55 left", () => {
    expect(reached("keep", 0.9, 0.7)).toBe(true);
    expect(reached("keep", 0.9, 0.69)).toBe(false);
    expect(reached("keep", 0.7, 0.55)).toBe(true);
    expect(reached("keep", 0.7, 0.54)).toBe(false);
    expect(reached("keep", 0.6, 0.55)).toBe(true);
  });

  it("allows 10 points less in a level position and 15 in a worse one", () => {
    expect(reached("level", 0.45, 0.35)).toBe(true);
    expect(reached("level", 0.45, 0.34)).toBe(false);
    expect(reached("hold", 0.35, 0.2)).toBe(true);
    expect(reached("hold", 0.35, 0.19)).toBe(false);
  });
});

describe("playing on", () => {
  it("starts from the better move: Stockfish answers, then it is your move 1 of 8", async () => {
    await begin();
    expect(step).toHaveBeenCalledWith(1, 5, ["d2d4"], null, expect.any(Number));
    expect(playOn.phase).toBe("yours");
    expect(playOn.node().san).toBe("exd4");
    expect(playOn.dests().get("f3")).toContain("d4");
    expect(text()).toMatch(/Playing on instead of 3\. h3 Keep your advantage For 8 moves against Stockfish\. Move 1 of 8 Your move\. 3\. d4 exd4/);
    // The review is left as it was, and the button is gone.
    expect(review.line?.nodes[0].san).toBe("d4");
    expect(playOn.offered()).toBeNull();
  });

  it("shows no evaluation bar and no arrow while it runs", async () => {
    expect(render(Review, { props: { id: 1 } }).body).toMatch(/class="evalbar/);
    await begin();
    const body = render(Review, { props: { id: 1 } }).body;
    expect(body).not.toMatch(/evalbar/);
    expect(body).not.toMatch(/\+2\.5/);
    expect(playOn.arrow).toBeNull();
  });

  it("lets an inaccuracy go on without a word", async () => {
    await begin();
    await play(MINE[0], good(1, 0.68, 0.09));
    expect(playOn.back).toBeNull();
    expect(playOn.phase).toBe("yours");
    expect(text()).toMatch(/Move 2 of 8 Your move\./);
  });

  it("marks only the piece on Hint", async () => {
    await begin();
    await playOn.hint();
    expect(playOn.hintSquare).toBe("f3");
    expect(playOn.arrow).toBeNull();
    await play(MINE[0], good(1));
    expect(playOn.hintSquare).toBeNull();
  });
});

describe("a move taken back", () => {
  /** 4. Bh6 leaves the bishop to the knight on g8. */
  const lost = {
    kind: "losesMaterial", amount: 3, trade: null, piece: { piece: "bishop", square: "h6", color: "white" }, already: false,
    motif: { kind: "hanging", by: { piece: "knight", square: "g8", color: "black" }, defended: false }, line: { from_ply: 8, san: ["Nxh6"], uci: ["g8h6"], key: 0, motif: null },
  };

  it("goes back after a moment, with the neutral words where nothing is sure", async () => {
    await begin();
    await play("d1e2", bad());
    expect(playOn.phase).toBe("back");
    expect(playOn.node().san).toBe("Qe2");
    expect(playOn.dests().size).toBe(0);
    expect(text()).toMatch(/4\. Qe2 is taken back\. That lets the advantage slip\. Try another move\./);
    vi.advanceTimersByTime(BACK_MS);
    expect(playOn.phase).toBe("yours");
    expect(playOn.node().san).toBe("exd4");
    expect(text()).toMatch(/Move 1 of 8/);
    expect(playOn.arrow).toBeNull();
  });

  it("shows the better move from the second miss at the same move on, as often as it takes", async () => {
    await begin();
    for (const [n, uci] of ["d1e2", "h1g1", "b1a3", "h2h4"].entries()) {
      await play(uci, bad());
      expect(playOn.arrow).toBeNull(); // not while the move still stands there
      vi.advanceTimersByTime(BACK_MS);
      expect(playOn.arrow).toEqual(n === 0 ? null : ["f3", "d4"]);
    }
    expect(text()).toMatch(/The arrow shows a better move/);
    // The next move starts afresh.
    await play(MINE[0], good(1));
    await play("h2h3", bad());
    vi.advanceTimersByTime(BACK_MS);
    expect(playOn.arrow).toBeNull();
    expect(playOn.taken).toBe(5);
  });

  it("gives the coach's reason where a piece is lost, in every voice, and never names the better move", async () => {
    for (const voice of ["standard", "burl", "mila"] as const) {
      settings.value.review.voice = voice;
      await begin();
      await play("c1h6", bad([lost], ["g8h6"]));
      expect(playOn.back?.coach).toBe(voice === "standard" ? null : voice);
      const said = text();
      expect(said).toMatch(/bishop/);
      expect(said).not.toMatch(/That lets the advantage slip|Nxd4|d4 you|better was/i);
      if (voice === "burl") expect(said).toContain("Burl");
      playOn.stop();
    }
  });

  it("says nothing it cannot be sure of: a guarded piece is not called free", async () => {
    settings.value.review.voice = "mila";
    await begin();
    // 4. Ng5: the bishop on c1 takes back.
    const guarded = { ...lost, piece: { piece: "knight", square: "g5", color: "white" }, motif: { ...lost.motif, by: { piece: "queen", square: "d8", color: "black" } }, line: { ...lost.line, san: ["Qxg5"], uci: ["d8g5"] } };
    await play("f3g5", bad([guarded], ["d8g5", "c1g5"]));
    expect(text()).toMatch(/That lets the advantage slip/);
  });

  it("does not repeat a coach's line in the same exercise", async () => {
    settings.value.review.voice = "burl";
    await begin();
    const said = new Set<string>();
    for (let i = 0; i < 3; i++) {
      await play("c1h6", bad([lost], ["g8h6"]));
      said.add(playOn.back!.sentences.map((s) => s.segments.map((x) => x.text).join("")).join(" "));
      vi.advanceTimersByTime(BACK_MS);
    }
    expect(said.size).toBe(3);
  });
});

describe("the end", () => {
  it.each([[0.5, 0.42, "Kept level"], [0.5, 0.38, "Not kept level"], [0.35, 0.22, "You held on"], [0.35, 0.18, "It got worse"]])("from %f to %f says: %s", async (from, to, words) => {
    await openBest(stored("mistake", from, 0));
    await through(to);
    expect(text()).toContain(words);
  });

  async function through(ep: number, loss = 0) {
    await begin();
    for (let i = 0; i < MOVES; i++) await play(MINE[i], good(i + 1, i === MOVES - 1 ? ep : 0.75, loss));
  }

  it("is kept after the eighth move, with the evaluation and the moves to step through", async () => {
    await through(0.72);
    expect(playOn.phase).toBe("done");
    expect(playOn.result).toMatchObject({ reached: true, over: null });
    expect(text()).toMatch(/Advantage kept Move 8 of 8 You held it for 8 moves against Stockfish\. Evaluation \+2\.5 → \+2\.5/);
    expect(playOn.node().san).toBe("Rfe1");
    playOn.goTo(0);
    expect(playOn.node().san).toBe("d4");
  });

  it("is not kept when small losses add up, and names them", async () => {
    await through(0.54, 0.06);
    expect(playOn.result?.reached).toBe(false);
    expect(playOn.result?.costly).toHaveLength(3);
    expect(text()).toMatch(/Advantage not kept Move 8 of 8 No single move lost it\. It went bit by bit: 4\. Nxd4 , 5\. Qxd4 and 6\. Nc3 \./);
  });

  it("does not tell of an answer to the last move that is not on the board", async () => {
    await begin();
    for (let i = 0; i < MOVES; i++) await play(MINE[i], i < MOVES - 1 ? good(i + 1) : { ...good(i, 0.02), score: { kind: "mate", value: -1 }, over: { points: 0, draw: null } });
    expect(playOn.result).toMatchObject({ reached: false, over: null });
    expect(text()).not.toMatch(/Checkmate/);
  });

  it("names the one move that cost most", async () => {
    await begin();
    for (let i = 0; i < MOVES; i++) await play(MINE[i], good(i + 1, 0.5, i === 3 ? 0.09 : 0.01));
    expect(text()).toMatch(/Advantage not kept Move 8 of 8 The costliest move was 7\. Bc4 \./);
  });

  it("comes early with mate", async () => {
    await begin();
    await play(MINE[0], { ...good(1), reply: null, score: null, ep: 1, over: { points: 1, draw: null } });
    expect(playOn.result).toMatchObject({ reached: true, over: "win", draw: null });
    expect(text()).toMatch(/Move 1 of 8 Checkmate\. That ends it early\./);
  });

  /** A move of yours that draws: not judged, no answer. */
  const drawn = (draw: DrawReason): ReviewPlayStep => ({ judged: null, best: null, score: null, ep: 0.5, reply: null, over: { points: 0.5, draw } });
  const STARTS = [[0.75, "keep"], [0.5, "level"], [0.35, "hold"]] as const;
  const WORDS = {
    keep: ["Advantage not kept", "You were better here."],
    level: ["Kept level", "A draw keeps it level."],
    hold: ["You held on", "You were worse here, so a draw is a good result."],
  };

  describe.each(STARTS)("a draw after a start at %f", (from, goal) => {
    async function draws(answer: ReviewPlayStep) {
      await openBest(stored("mistake", from, 0));
      await begin();
      await play(MINE[0], answer);
      expect(playOn.back).toBeNull(); // the game is over: nothing is taken back
      expect(playOn.result).toMatchObject({ reached: goal !== "keep", over: "draw", score: null, costly: [] });
      const [title, meaning] = WORDS[goal];
      expect(text()).toContain(title);
      expect(text()).toContain(meaning);
    }

    it("by stalemate says what stalemate is, and who has no move", async () => {
      await draws(drawn("stalemate"));
      expect(text()).toContain("That's stalemate: Stockfish isn't in check but has no legal move, so the game is a draw.");
      playOn.stop();
      await draws({ ...good(1), over: { points: 0.5, draw: "stalemate" } });
      expect(text()).toContain("That's stalemate: you aren't in check but have no legal move, so the game is a draw.");
    });

    it("by the same position three times", async () => {
      await draws(drawn("repetition"));
      expect(text()).toContain("That's a draw: the same position came up three times.");
    });

    it("by too little left to mate, or 50 moves", async () => {
      await draws(drawn("material"));
      expect(text()).toContain("neither side has enough left to checkmate");
      playOn.stop();
      await draws(drawn("fiftyMoves"));
      expect(text()).toContain("50 moves without a capture or a pawn move");
    });
  });

  it("starts over with Again and leads back to the move of the game", async () => {
    await through(0.72);
    step.mockResolvedValueOnce({ judged: null, best: null, score: null, ep: 0.75, reply: THEIRS[0], over: null });
    playOn.again();
    await vi.advanceTimersByTimeAsync(REPLY_MS);
    expect([playOn.phase, playOn.number(), playOn.moves.length, playOn.taken]).toEqual(["yours", 1, 2, 0]);
    playOn.toGame();
    expect(playOn.on).toBe(false);
    expect(review.current?.san).toBe("h3");
    expect(review.line).toBeNull();
  });
});

describe("stopping halfway", () => {
  it("leads back to the better move and drops the answer still on its way", async () => {
    await begin();
    let answer: (s: ReviewPlayStep) => void = () => {};
    step.mockReturnValueOnce(new Promise((r) => (answer = r)));
    playOn.play("f3", "d4");
    expect(playOn.phase).toBe("thinking");
    playOn.escape();
    expect(stop).toHaveBeenCalled();
    expect(playOn.on).toBe(false);
    expect(review.line && review.lineIndex()).toBe(0);
    answer(good(1));
    await vi.advanceTimersByTimeAsync(REPLY_MS);
    expect([playOn.on, playOn.moves.length]).toEqual([false, 0]);
    // Nothing of it is in the game's moves, and it can start again.
    expect(review.mainline().map((n) => n.san)).toEqual(GAME.map(([san]) => san));
    expect(review.mainline()[3].children).toHaveLength(1);
    expect(playOn.offered()).toBe("keep");
  });

  it("stops while a move is being taken back", async () => {
    await begin();
    await play("d1e2", bad());
    playOn.stop();
    vi.advanceTimersByTime(BACK_MS);
    expect([playOn.on, playOn.arrow, playOn.back]).toEqual([false, null, null]);
  });

  it("ends when Play is opened", async () => {
    await begin();
    step.mockResolvedValueOnce(good(1));
    playOn.play("f3", "d4");
    app.playOn("lichess");
    await vi.advanceTimersByTimeAsync(REPLY_MS);
    expect(playOn.on).toBe(false);
    expect(stop).toHaveBeenCalled();
  });

  it("says when Stockfish does not answer, and can start again", async () => {
    await begin();
    step.mockRejectedValueOnce("no engine found");
    playOn.play("f3", "d4");
    await flush();
    expect(playOn.phase).toBe("error");
    expect(text()).toContain("Stockfish did not answer: no engine found");
    playOn.escape();
    expect(playOn.on).toBe(false);
  });
});
