import { describe, expect, it } from "vitest";
import { Chess } from "chessops/chess";
import { parseUci } from "chessops/util";
import type { NormalMove } from "chessops/types";
import { resultOf, standardUci, yourPlies } from "./drill.svelte";
import { legal } from "./puzzles.svelte";
import type { LearnedLine, OpeningLine } from "./ipc";
import { daysUntil, findLearned, isDue, isMine, learnedMoves, moveText, positionAt, rowVariation, shortName, toMove, trainDates } from "./openings.svelte";

const ITALIAN = ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4"];

function learned(over: Partial<LearnedLine>): LearnedLine {
  return {
    id: 1, side: "white", moves: ITALIAN, name: "Italian Game", eco: "C50", opening: "italian", added_at: 0,
    attempts: 0, last_result: null, step: 0, due_at: 0, last_at: null, opening_name: "Italian Game", main: true, ...over,
  };
}

describe("lines", () => {
  it("knows whose move it is and numbers the moves", () => {
    expect([0, 1, 2].map((i) => isMine(i, "white"))).toEqual([true, false, true]);
    expect([0, 1, 2].map((i) => isMine(i, "black"))).toEqual([false, true, false]);
    expect(moveText(0, "e4")).toBe("1.e4");
    expect(moveText(1, "e5")).toBe("e5");
    expect(moveText(4, "Bc4")).toBe("3.Bc4");
  });

  it("plays a line to a ply", () => {
    expect(positionAt(ITALIAN, 0)).toEqual({ fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", last: undefined, turn: "white" });
    const p = positionAt(ITALIAN, 5);
    expect(p.fen).toBe("r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3");
    expect(p.last).toEqual(["f1", "c4"]);
    expect(p.turn).toBe("black");
    // Castling as the king's two-square move.
    expect(positionAt(["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "f8c5", "e1g1"], 7).fen.startsWith("r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQ1RK1")).toBe(true);
    // Stops at an illegal move.
    expect(positionAt(["e2e4", "e2e4"], 2).last).toEqual(["e2", "e4"]);
  });

  it("names a variation without its opening", () => {
    expect(shortName("Italian Game", "Italian Game: Two Knights Defense")).toBe("Two Knights Defense");
    expect(shortName("King's Gambit", "King's Gambit, Falkbeer")).toBe("Falkbeer");
    expect(shortName("Italian Game", "Italian Game")).toBe("");
    expect(shortName("Italian Game", "Ruy Lopez")).toBe("Ruy Lopez");
  });
});

describe("learned lines", () => {
  it("finds a line by side and moves", () => {
    const list = [learned({ id: 1 }), learned({ id: 2, side: "black" })];
    expect(findLearned(list, "black", ITALIAN)?.id).toBe(2);
    expect(findLearned(list, "white", ITALIAN.slice(0, 4))).toBeUndefined();
  });

  it("is due when its date has come", () => {
    expect(isDue(learned({ due_at: 100 }), 100)).toBe(true);
    expect(isDue(learned({ due_at: 101 }), 100)).toBe(false);
    expect(isDue(learned({ due_at: null }), 100)).toBe(false);
  });

  it("counts calendar days", () => {
    const now = new Date(2026, 11, 8, 23, 0).getTime();
    expect(daysUntil(new Date(2026, 11, 8, 23, 30).getTime(), now)).toBe(0);
    expect(daysUntil(new Date(2026, 11, 9, 0, 30).getTime(), now)).toBe(1);
    expect(daysUntil(new Date(2026, 11, 15).getTime(), now)).toBe(7);
    expect(daysUntil(now - 5 * 86_400_000, now)).toBe(0);
  });

  it("names a row's variation only when its opening has two lines", () => {
    const main = learned({ id: 1 });
    const fried = learned({ id: 2, main: false, moves: [...ITALIAN, "g8f6"], name: "Italian Game: Two Knights Defense, Fried Liver Attack" });
    const scotch = learned({ id: 3, opening: "scotch", opening_name: "Scotch Game", name: "Scotch Game" });
    const list = [main, fried, scotch];
    expect(rowVariation(main, list, "Main line")).toBe("Main line");
    expect(rowVariation(fried, list, "Main line")).toBe("Fried Liver Attack");
    expect(rowVariation(scotch, list, "Main line")).toBeNull();
  });
});

describe("the side you learn a line as", () => {
  // Caro-Kann Exchange: 1.e4 c6 2.d4 d5 3.exd5, White's choice; Black answers 3...cxd5.
  const exchange: OpeningLine = {
    name: "Caro-Kann Defense: Exchange Variation", eco: "B13", side: "white", side_open: false,
    san: ["e4", "c6", "d4", "d5", "exd5"], uci: ["e2e4", "c7c6", "d2d4", "d7d5", "e4d5"],
    answer: { uci: "c6d5", san: "cxd5" },
  };

  it("knows who is to move", () => {
    expect([0, 1, 5].map(toMove)).toEqual(["white", "black", "black"]);
  });

  it("ends a learned line with your move", () => {
    expect(learnedMoves(exchange, "white")).toEqual({ uci: exchange.uci, san: exchange.san, answer: false });
    const asBlack = learnedMoves(exchange, "black");
    expect(asBlack.answer).toBe(true);
    expect(asBlack.uci.at(-1)).toBe("c6d5");
    expect(asBlack.san.at(-1)).toBe("cxd5");
  });

  it("leaves a line without an answer as it is", () => {
    expect(learnedMoves({ ...exchange, answer: null }, "black").answer).toBe(false);
  });
});

describe("the drill", () => {
  it("asks for your moves only", () => {
    expect(yourPlies(5, "white")).toEqual([0, 2, 4]);
    expect(yourPlies(6, "black")).toEqual([1, 3, 5]);
  });

  it("writes castling as the king's two squares, the way the line has it", () => {
    const pos = Chess.default();
    for (const u of ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "g8f6"]) pos.play(parseUci(u)!);
    const castle = legal(pos, "e1g1")! as NormalMove;
    expect(standardUci(pos, castle)).toBe("e1g1");
    expect(standardUci(pos, legal(pos, "d2d3")! as NormalMove)).toBe("d2d3");
  });

  it("counts a shown move over a hint over a wrong move", () => {
    expect(resultOf(false, 0, 0)).toBe("solved");
    expect(resultOf(false, 0, 2)).toBe("mistake");
    expect(resultOf(false, 1, 2)).toBe("hint");
    expect(resultOf(true, 1, 2)).toBe("failed");
  });
});

describe("trainDates", () => {
  // Local times on one day, as the Train list sees them.
  const at = (day: number, hour: number) => new Date(2026, 11, day, hour).getTime();
  const morning = at(9, 9);

  it("says a line due tonight is due later today, not that it is due now", () => {
    const l = learned({ due_at: at(9, 20), last_at: at(8, 20) });
    expect(isDue(l, morning)).toBe(false);
    expect(trainDates(l, morning)).toEqual({ next: { key: "later" }, last: { key: "yesterday" } });
  });

  it("names due now, tomorrow and later days, and when the line was last practiced", () => {
    expect(trainDates(learned({ due_at: at(8, 20), last_at: at(7, 20) }), morning).next).toEqual({ key: "now" });
    expect(trainDates(learned({ due_at: at(10, 8), last_at: at(9, 8) }), morning)).toEqual({ next: { key: "tomorrow" }, last: { key: "today" } });
    expect(trainDates(learned({ due_at: at(12, 8), last_at: at(2, 8) }), morning)).toEqual({ next: { key: "days", n: 3 }, last: { key: "days", n: 7 } });
    expect(trainDates(learned({ due_at: morning, last_at: null }), morning)).toEqual({ next: { key: "now" }, last: { key: "never" } });
  });
});
