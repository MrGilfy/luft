// Puzzle runs and theme sets in the store: lives, the clock, nothing rated in a run, the run
// stored once; a set of ten rated puzzles of one theme; a finished run's puzzles played again.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PuzzleItem, RunRecord } from "./ipc";

const finished: RunRecord[] = [];
const sets: RunRecord[] = [];
const attempts: unknown[] = [];
let lichessIds = 100;

vi.mock("./ipc", () => ({
  inApp: false,
  ipc: {
    puzzleRunInfo: async (mode: string) => ({ seconds: mode === "clock3" ? 180 : null, lives: 3, best: 4, recent: [], ready: true }),
    puzzleRunPuzzles: async (_mode: string, from: number) => Array.from({ length: 8 }, (_, i) => puzzle(from + i)),
    puzzleRunFinish: async (run: RunRecord) => {
      finished.push(run);
      return { id: 1, best_before: 4, best: Math.max(4, run.score) };
    },
    puzzleSetInfo: async () => ({ size: 10, best: 6, recent: [] }),
    puzzleSetFinish: async (run: RunRecord) => {
      sets.push(run);
      return { id: 2, best_before: 6, best: Math.max(6, run.score) };
    },
    puzzleNextLichess: async (pick: { theme: string | null }) => ({ ...puzzle(0), id: lichessIds++, themes: [pick.theme ?? ""], external_id: null }),
    puzzleAttempt: async (...args: unknown[]) => {
      attempts.push(args);
      return null;
    },
    puzzleCheck: async () => {
      throw new Error("a run never asks the engine");
    },
  },
}));
vi.mock("./sound", () => ({ sounds: { play: () => {}, step: () => {} }, soundFor: () => "move" }));
vi.mock("./settings.svelte", () => ({ settings: { value: {} } }));

/** Black to move: Nxf3+ Qxf3 Bxd4 wins; a6 is wrong. */
function puzzle(n: number): PuzzleItem {
  return {
    id: 0,
    source: "lichess",
    fen: "r2q1rk1/ppp3p1/3ppn1p/2b1p3/1P1nP2B/P1NP1N2/2P2PPP/R2Q1RK1 b - - 0 11",
    solution: ["d4f3", "d1f3", "c5d4"],
    kind: "win",
    themes: [],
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
    rating: 600 + 40 * n,
    source_url: null,
    external_id: `p${n}`,
  };
}

const { puzzles } = await import("./puzzles.svelte");
const settle = async () => {
  for (let i = 0; i < 5; i++) await vi.advanceTimersByTimeAsync(1);
};

async function solve() {
  await puzzles.play("d4", "f3");
  await vi.advanceTimersByTimeAsync(200); // the reply
  await puzzles.play("c5", "d4");
  await vi.advanceTimersByTimeAsync(400); // the next puzzle
}

async function miss() {
  await puzzles.play("a7", "a6");
  await vi.advanceTimersByTimeAsync(700);
}

describe("puzzle runs", () => {
  let clock = 0;
  beforeEach(() => {
    vi.useFakeTimers();
    vi.spyOn(performance, "now").mockImplementation(() => clock);
    finished.length = 0;
    sets.length = 0;
    attempts.length = 0;
    clock = 0;
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("ends Three lives on the third mistake and stores the run unrated", async () => {
    puzzles.setMode("lives");
    await settle();
    await puzzles.startRun();
    expect(puzzles.running).toBe(true);
    expect(puzzles.current?.external_id).toBe("p0");
    await solve();
    expect(puzzles.run?.score).toBe(1);
    expect(puzzles.current?.external_id).toBe("p1");
    await miss();
    await solve();
    await miss();
    expect(puzzles.running).toBe(true);
    await miss();
    await settle();
    expect(puzzles.run?.phase).toBe("over");
    expect(finished).toHaveLength(1);
    const r = finished[0];
    expect([r.mode, r.score, r.mistakes, r.theme]).toEqual(["lives", 2, 3, null]);
    expect(r.items.map((i) => [i.lichess_id, i.result])).toEqual([
      ["p0", "solved"],
      ["p1", "failed"],
      ["p2", "solved"],
      ["p3", "failed"],
      ["p4", "failed"],
    ]);
    expect(attempts).toHaveLength(0);
    // Hints and the solution are off in a run.
    puzzles.hintNext();
    expect(puzzles.hint).toBe(0);
  });

  it("ends a clock run when the time is up and can start again", async () => {
    puzzles.setMode("clock3");
    await settle();
    await puzzles.startRun();
    await solve();
    expect(puzzles.left()).toBe(180_000);
    clock = 179_000;
    await vi.advanceTimersByTimeAsync(200);
    expect(puzzles.left()).toBe(1_000);
    expect(puzzles.running).toBe(true);
    clock = 180_000;
    await vi.advanceTimersByTimeAsync(200);
    await settle();
    expect(puzzles.run?.phase).toBe("over");
    expect(finished.map((r) => [r.mode, r.score, r.mistakes])).toEqual([["clock3", 1, 0]]);
    // Again: a fresh run from the start of the ramp.
    await puzzles.startRun();
    expect([puzzles.running, puzzles.run?.score, puzzles.current?.rating]).toEqual([true, 0, 600]);
    await puzzles.endRun();
    expect(finished).toHaveLength(1);
    // Back to practice: no run left.
    puzzles.setMode("practice");
    expect(puzzles.run).toBeNull();
  });

  it("plays a theme set of ten rated puzzles and stores it with its theme", async () => {
    puzzles.loaded = true;
    puzzles.lichessReady = true;
    puzzles.train("fork");
    await settle();
    expect([puzzles.mode, puzzles.inSet, puzzles.run?.theme]).toEqual(["theme", true, "fork"]);
    for (let n = 0; n < 10; n++) {
      expect(puzzles.current?.themes).toEqual(["fork"]);
      if (n === 3) {
        puzzles.showSolution();
      } else {
        if (n === 5) puzzles.hintNext();
        await puzzles.play("d4", "f3");
        await vi.advanceTimersByTimeAsync(500);
        await puzzles.play("c5", "d4");
      }
      // No skipping: the next one only once this one is done.
      await puzzles.next();
      await settle();
    }
    expect(puzzles.run?.phase).toBe("over");
    expect(sets).toHaveLength(1);
    const r = sets[0];
    expect([r.mode, r.theme, r.score, r.mistakes, r.items.length]).toEqual(["theme", "fork", 9, 2, 10]);
    expect(r.items.map((i) => i.result)).toEqual(["solved", "solved", "solved", "failed", "solved", "hint", "solved", "solved", "solved", "solved"]);
    expect(r.items.every((i) => i.puzzle_id !== null && i.lichess_id === null)).toBe(true);
    // Rated as in practice: one attempt each.
    expect(attempts).toHaveLength(10);
  });

  it("plays a finished run's puzzle again, unrated, and goes back to the result", async () => {
    puzzles.setMode("lives");
    await settle();
    await puzzles.startRun();
    await miss();
    await miss();
    await miss();
    await settle();
    expect(puzzles.run?.phase).toBe("over");
    // The board does not move after a run.
    expect(puzzles.dests().size).toBe(0);
    puzzles.replay(1);
    expect([puzzles.replaying, puzzles.current?.external_id]).toEqual([true, "p1"]);
    expect(puzzles.dests().size).toBeGreaterThan(0);
    // A wrong move is a try again, as in practice; the engine is not asked.
    await puzzles.play("a7", "a6");
    await vi.advanceTimersByTimeAsync(700);
    expect(puzzles.status).toBe("wrong");
    await puzzles.play("d4", "f3");
    await vi.advanceTimersByTimeAsync(500); // the reply at practice pace
    await puzzles.play("c5", "d4");
    expect([puzzles.status, puzzles.result]).toEqual(["solved", "mistake"]);
    expect(attempts).toHaveLength(0);
    expect(finished).toHaveLength(1);
    puzzles.endReplay();
    expect([puzzles.replaying, puzzles.current, puzzles.run?.phase]).toEqual([false, null, "over"]);
  });
});
