import { describe, expect, it } from "vitest";
import { attemptResult, isDue, lastPiece, mistakeKey, pickNext, topicCounts } from "./endgames.svelte";
import { m } from "./i18n";
import type { DrillInfo, EndgameProgress } from "./ipc";

const NOW = 1_000_000_000_000;
const fresh: EndgameProgress = { attempts: 0, solved: 0, last_result: null, step: 0, due_at: null, best_moves: null };

function drill(id: string, progress: Partial<EndgameProgress> = {}, topic: DrillInfo["topic"] = "mates"): DrillInfo {
  return { id, topic, goal: "mate", fen: "8/8/8/4k3/8/8/8/3QK3 w - - 0 1", user: "white", ready: true, random: false, game: null, progress: { ...fresh, ...progress } };
}

describe("endgame drills", () => {
  it("picks due drills first, then new ones, then the next in the list", () => {
    const done = { attempts: 1, solved: 1, last_result: "solved" as const, due_at: NOW + 1 };
    const list = [drill("a", done), drill("b"), drill("c", { ...done, due_at: NOW - 1 }), drill("d", done)];
    expect(pickNext(list, "mates", null, NOW)?.id).toBe("c");
    expect(pickNext(list, "mates", "c", NOW)?.id).toBe("b");
    const allDone = [drill("a", done), drill("b", done), drill("c", done)];
    expect(pickNext(allDone, "mates", "b", NOW)?.id).toBe("c");
    expect(pickNext(allDone, "mates", "c", NOW)?.id, "round again").toBe("a");
  });

  it("stays in the topic and skips drills whose tables are missing", () => {
    const list = [drill("m"), { ...drill("p", {}, "pawns"), ready: false }, drill("q", {}, "pawns")];
    expect(pickNext(list, "pawns", null, NOW)?.id).toBe("q");
    expect(pickNext(list, "rooks", null, NOW)).toBeNull();
  });

  it("counts any hint as help when the goal is reached, and only the rest as missed", () => {
    expect(attemptResult("mate", 0, 0)).toBe("solved");
    expect(attemptResult("held", 0, 2)).toBe("mistake");
    expect(attemptResult("promoted", 1, 0)).toBe("hint");
    expect(attemptResult("mate", 2, 3), "the arrow is help too (unlike Puzzles)").toBe("hint");
    expect(attemptResult("dead_draw", 2, 0)).toBe("hint");
    for (const r of ["too_slow", "shown", "ended"] as const) expect(attemptResult(r, 0, 0)).toBe("failed");
  });

  it("names the other side's only piece and its square", () => {
    expect(lastPiece("K7/2R5/6k1/7p/8/8/8/8 w - - 0 1", "white")).toEqual({ role: "p", square: "h5" });
    expect(lastPiece("8/8/8/3k4/8/3r4/8/Q3K3 w - - 0 1", "white")).toEqual({ role: "r", square: "d3" });
    expect(lastPiece("8/8/8/3k4/8/3r4/8/Q3K3 b - - 0 1", "black")).toEqual({ role: "q", square: "a1" });
    expect(lastPiece("8/8/8/4k3/8/8/8/3QK3 w - - 0 1", "white"), "bare king").toBeNull();
    expect(lastPiece("8/8/p7/8/1k2K3/8/1p5P/8 w - - 0 1", "white"), "two pawns").toBeNull();
  });

  it("names how a mistake changed the result, with a text for each", () => {
    expect(mistakeKey("win", "draw")).toBe("win-draw");
    expect(mistakeKey("win", "loss")).toBe("win-loss");
    expect(mistakeKey("draw", "loss")).toBe("draw-loss");
    for (const k of ["win-draw", "win-loss", "draw-loss"] as const) expect(m.endgames.mistake[k]).toContain("{move}");
  });

  it("counts solved and due drills per topic", () => {
    const list = [drill("a", { attempts: 2, solved: 1, due_at: NOW - 5 }), drill("b", { attempts: 1, solved: 0, due_at: NOW + 5 }), drill("c"), drill("x", {}, "pawns")];
    expect(topicCounts(list, "mates", NOW)).toEqual({ n: 3, solved: 1, due: 1 });
    expect(isDue(drill("n"), NOW)).toBe(false);
  });

  it("has a name and an aim for every built-in drill", () => {
    const ids = ["mate-q-1", "mate-q-2", "mate-r-1", "mate-r-2", "mate-bb-1", "mate-bn-1", "mate-bn-2", "pawn-win-1", "pawn-win-2", "pawn-win-3", "pawn-draw-1", "pawn-draw-2", "pawn-square-1", "pawn-square-2", "mate-q-random", "mate-r-random", "mate-bb-random", "mate-bn-random", "pp-race", "pp-escort", "pp-catch", "pp-race-draw", "rp-cut-1", "rp-cut-2", "rp-king-1", "rp-king-2", "rp-behind", "rp-check", "rp-hold-1", "rp-hold-2", "rp-pawn-1", "rp-pawn-2", "rp-pawn-3", "lucena-1", "lucena-2", "philidor-1", "philidor-2", "saavedra", "qp-centre", "qp-knight", "qp-bishop", "qp-rook", "q-rook"];
    const texts = m.endgames.drill as Record<string, { name: string; aim: string }>;
    expect(Object.keys(texts).sort()).toEqual([...ids].sort());
  });
});
