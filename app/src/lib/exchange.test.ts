import { describe, expect, it } from "vitest";
import { parseSquare } from "chessops/util";
import { capture, captureWith, holds, inDanger, reach, saved, threatened } from "./exchange";
import { played, setup } from "./explain";
import { DEVELOPMENT, happenings, reasonFor, weigh, type Course } from "./coach-truth";
import { voiceGame, type RatedMove } from "./coach";
import type { Board } from "./explain";
import { COACH_LINES } from "./i18n/coach-lines";
import { en } from "./i18n/en";
import type { Does, MoveClassId, PieceAt } from "./ipc";

// Every position here is made up for its test.

const sq = (s: string) => parseSquare(s)!;
const at = (piece: PieceAt["piece"], square: string, color: PieceAt["color"] = "white"): PieceAt => ({ piece, square, color });
const does = (uci: string, ideas: Does["ideas"] = [], develops: string | null = null): Does => ({ uci, develops, ideas, threatensMate: false });
const move = (fen: string, uci: string) => {
  const before = setup(fen)!;
  return { before, after: played(before, uci)!, from: sq(uci.slice(0, 2)), to: sq(uci.slice(2, 4)) };
};
const names = (list: PieceAt[]) => list.map((x) => `${x.piece} ${x.square}`);

/** The knight leaves d2 for c4: it looks at b2, which the bishop on c1 guards all along. */
const A = { fen: "6k1/5pb1/6p1/8/8/3P4/PPPN1PPP/R1BQ1RK1 w - - 0 1", d: does("d2c4", [{ kind: "defends", target: at("pawn", "b2") }]) };
/** The bishop goes to g7: it guards the knight on f6, which the queen guards all along. */
const B = { fen: "rnbqkb1r/pppp1p1p/4pnp1/6B1/3P4/2N5/PPP1PPPP/R2QKBNR b KQkq - 0 1", d: does("f8g7", [{ kind: "defends", target: at("knight", "f6", "black") }, { kind: "fianchetto", square: "g7" }, { kind: "clearsCastling", long: false }], "bishop") };

const course = (more: Partial<Course> = {}): Course => ({ touched: new Set(), opening: true, ...more });
const reason = (fen: string, d: Does, c = course()) => {
  const { before, after } = move(fen, d.uci);
  return reasonFor(before, after, d, null, { user: before.turn, fen, uci: d.uci }, c);
};
const say = (coach: "burl" | "mila", fen: string, d: Does, cls: MoveClassId = "best", game = 1) => {
  const user = setup(fen)!.turn;
  const ply = user === "white" ? 13 : 14;
  const board: Board = { user, fen, uci: d.uci, ply, ideas: { ply, played: d, best: null, reply: null } };
  const rated: RatedMove[] = [{ ply, color: user, class: cls, phase: "opening" }];
  const v = voiceGame(game, user, rated, () => [], { coach, board: (p) => (p === ply ? board : null) });
  return { text: (v.said.get(ply) ?? []).map((s) => s.segments.map((x) => x.text).join("")).join(" "), ids: v.lines[ply] ?? [] };
};

describe("a capture played out", () => {
  it("counts what each side takes, not how many guards there are", () => {
    // Pawn takes a guarded knight: won. Rook takes a guarded pawn: lost.
    expect(captureWith(setup("4k3/8/2p5/3n4/4P3/8/8/4K3 w - - 0 1")!, sq("e4"), sq("d5"))).toBe(2);
    expect(captureWith(setup("4k3/8/2p5/3p4/8/8/8/3RK3 w - - 0 1")!, sq("d1"), sq("d5"))).toBe(-4);
    // Two attackers on a pawn guarded once.
    expect(capture(setup("4k3/8/5n2/3p4/8/2N5/8/3RK3 w - - 0 1")!, sq("d5"))).toBe(1);
    expect(capture(setup("4k3/8/8/3p4/8/8/8/4K3 w - - 0 1")!, sq("d5"))).toBeNull();
  });

  it("sees the piece behind another one, and a guard that is pinned", () => {
    // Rook and queen on the file against one guard.
    expect(capture(setup("4k3/2n5/8/3p4/8/8/3R4/3QK3 w - - 0 1")!, sq("d5"))).toBe(-1);
    expect(capture(setup("4k3/8/8/3p4/8/8/3R4/3QK3 w - - 0 1")!, sq("d5"))).toBe(1);
    // The knight on e7 is pinned to its king: it guards nothing.
    expect(inDanger(setup("4k3/4n3/8/3p4/8/2N5/8/4RK2 b - - 0 1")!, sq("d5"))).toBe(true);
    expect(inDanger(setup("4k3/4n3/8/3p4/8/2N5/8/5K2 b - - 0 1")!, sq("d5"))).toBe(false);
  });
});

describe("what a move really guards and threatens", () => {
  const saves = (fen: string, uci: string) => { const m = move(fen, uci); return names(saved(m.before, m.after, m.from, m.to)); };
  const hits = (fen: string, uci: string) => { const m = move(fen, uci); return names(threatened(m.before, m.after, m.to)); };

  it("guards a piece only when it could be won before and cannot any more", () => {
    expect(saves(A.fen, "d2c4")).toEqual([]);
    expect(saves(B.fen, "f8g7")).toEqual([]);
    // The same knight move, with no bishop on c1.
    expect(saves("6k1/5pb1/6p1/8/8/3P4/PPPN1PPP/R2Q1RK1 w - - 0 1", "d2c4")).toEqual(["pawn b2"]);
    // Guarded now, and still lost: a pawn attacks the rook.
    expect(saves("4k3/8/8/2p5/3R4/8/8/2K1B3 w - - 0 1", "e1c3")).toEqual([]);
  });

  it("threatens a piece only when it would win something", () => {
    // The bishop attacks a guarded knight: nothing threatens.
    expect(hits("4k3/2p5/3n4/8/8/8/8/2B1K3 w - - 0 1", "c1f4")).toEqual([]);
    expect(hits("4k3/8/3n4/8/8/8/8/2B1K3 w - - 0 1", "c1f4")).toEqual(["knight d6"]);
    // Guarded, but worth more.
    expect(hits("4k3/2p5/3q4/8/8/6P1/8/2B1K3 w - - 0 1", "c1f4")).toEqual(["queen d6"]);
    // The attacker can be taken itself.
    expect(hits("4k3/8/3n4/6p1/8/8/8/2B1K3 w - - 0 1", "c1f4")).toEqual([]);
  });

  it("leaves of a move's ideas only those that matter", () => {
    const kinds = (fen: string, d: Does, won = false) => weigh(setup(fen), d, won)!.ideas.map((x) => x.kind);
    expect(kinds(A.fen, A.d)).toEqual([]);
    // A check that wins nothing, and a trade called "there for the taking".
    expect(kinds("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", does("a1a8", [{ kind: "givesCheck" }]))).toEqual([]);
    const trade = does("c3d5", [{ kind: "takes", piece: at("knight", "d5", "black") }]);
    expect(kinds("4k3/8/2p5/3n4/8/2N5/8/4K3 w - - 0 1", trade, true)).toEqual([]);
    expect(kinds("4k3/8/2p5/3n4/8/2N5/8/4K3 w - - 0 1", trade)).toEqual(["takes"]);
    // A pin on a queen that is guarded by a queen pins nothing.
    const pin = does("d1a4", [{ kind: "pins", piece: at("knight", "c6", "black"), to: "queen" }]);
    expect(kinds("4k3/1p1q4/2n5/8/8/8/8/3QK3 w - - 0 1", pin)).toEqual([]);
  });
});

describe("the one reason for a good move", () => {
  it("says for a knight that leaves the bishop's way what it opens, not what it guards", () => {
    expect(reason(A.fen, A.d, course({ touched: new Set(["b1", "d2"]) }))).toMatchObject({ situation: "opensPath", piece: "bishop", square: sq("c1"), traits: ["byKnight"] });
    for (const coach of ["burl", "mila"] as const)
      for (let game = 1; game <= 12; game++) {
        const { text, ids } = say(coach, A.fen, A.d, "best", game);
        expect(text).toContain("bishop");
        expect(ids).toEqual([expect.stringMatching(/^opensPath\./)]);
      }
  });

  it("says for the bishop on g7 that the king can castle now, not that it guards the knight", () => {
    expect(reason(B.fen, B.d)).toMatchObject({ situation: "allowsCastling", piece: "bishop" });
    for (const coach of ["burl", "mila"] as const)
      for (let game = 1; game <= 12; game++) {
        const { text, ids } = say(coach, B.fen, B.d, "best", game);
        expect(text).toMatch(/castl/i);
        expect(ids).toEqual([expect.stringMatching(/^allowsCastling\./)]);
      }
  });

  it("still says it where the guard or the threat is real", () => {
    expect(say("burl", "6k1/5pb1/6p1/8/8/3P4/PPPN1PPP/R2Q1RK1 w - - 0 1", A.d).ids[0]).toMatch(/^protects\./);
    expect(say("mila", "4k3/8/3n4/8/8/8/8/2B1K3 w - - 0 1", does("c1f4", [{ kind: "attacksPiece", target: at("knight", "d6", "black") }], "bishop")).ids[0]).toMatch(/^attacks\./);
  });

  it("goes by rank: material, danger, castling, threat, development, center, the rest", () => {
    // Takes a loose pawn and attacks the queen.
    expect(reason("3qk3/8/8/4p3/8/5N2/8/4K3 w - - 0 1", does("f3e5", [{ kind: "takes", piece: at("pawn", "e5", "black") }]))?.situation).toBe("takes");
    // The knight runs from a pawn and hits the rook.
    expect(reason("4k3/7r/8/8/1p6/2N5/8/4K3 w - - 0 1", does("c3d5"))?.situation).toBe("retreats");
    // A threat before development.
    expect(reason("4k3/8/3n4/8/8/8/8/2B1K3 w - - 0 1", does("c1f4", [], "bishop"))?.situation).toBe("attacks");
    // The pawn takes the center and opens the bishop's way: development first.
    const e4 = does("e2e4", [{ kind: "takesCentre", square: "e4" }]);
    expect(reason("rnbqkbnr/pppp1ppp/4p3/8/8/6P1/PPPPPP1P/RNBQKBNR w KQkq - 0 1", e4)?.situation).toBe("opensPath");
    // Later in the game it is the center.
    expect(reason("rnbqkbnr/pppp1ppp/4p3/8/8/6P1/PPPPPP1P/RNBQKBNR w KQkq - 0 1", e4, course({ opening: false }))?.plain?.ideas).toEqual([{ kind: "takesCentre", square: "e4" }]);
    // Nothing that matters: nothing.
    expect(reason("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1", does("d1c1"), course({ opening: false }))).toBeNull();
  });

  it("tells the ways of developing apart", () => {
    const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    expect(reason(START, does("g1f3", [], "knight"))).toMatchObject({ situation: "comesOut", piece: "knight" });
    // The same knight, once it has moved and come home again, is not new; f3 is only more active.
    expect(reason(START, does("g1f3"), course({ touched: new Set(["g1"]) }))?.situation).not.toBe("comesOut");
    // Two pieces between king and rook: castling is not possible yet.
    expect(reason("rnbqkbnr/pppppppp/8/8/8/6P1/PPPPPPBP/RNBQK1NR w KQkq - 0 1", does("g1f3", [], "knight"))?.situation).toBe("allowsCastling");
    expect(reason("4k3/pppppppp/8/8/8/6P1/PPPPPPBP/RNBQK1NR w - - 0 1", does("g1f3", [], "knight"))?.situation).toBe("comesOut");
    // A capture is told as a capture.
    expect(reason("4k3/8/2p5/3n4/8/2N5/8/4K3 w - - 0 1", does("c3d5", [{ kind: "takes", piece: at("knight", "d5", "black") }]))?.situation).toBe("takes");
    expect(reach(setup(START)!, sq("c1"))).toBe(0);
  });

  it("tells a threat of a pawn that can be taken itself, and a pin that holds, before development", () => {
    // The pawn on d5 opens the bishop's way and can be taken; still the bishop on c4 has to go.
    const d5 = does("d7d5", [{ kind: "attacksPiece", target: at("bishop", "c4") }]);
    const fen = "rnbqkb1r/pppp1ppp/5n2/4p3/2B1P3/2N5/PPPP1PPP/R1BQK1NR b KQkq - 0 1";
    expect(reason(fen, d5)).toMatchObject({ situation: "attacks", piece: "bishop" });
    // Where taking the pawn costs as much as it threatens, there is no threat.
    const { before, after } = move("4k3/8/8/4p3/2P5/8/3P4/4K3 w - - 0 1", "d2d4");
    expect(names(threatened(before, after, sq("d4")))).toEqual([]);
    // The bishop takes the pawn that attacks it: nothing is threatened.
    const free = move("4k3/8/8/8/5b2/8/4P3/4K3 w - - 0 1", "e2e3");
    expect(names(threatened(free.before, free.after, sq("e3")))).toEqual([]);
    // A trade: the queen takes back, so it is told as a trade and not as an attack on her.
    expect(reason("rnbqkb1r/ppp1pppp/3p1n2/8/3P2b1/4PN1P/PPP2PP1/RNBQKB1R b KQkq - 0 1", does("g4f3", [{ kind: "takes", piece: at("knight", "f3") }]))?.situation).toBe("takes");
    // The knight on f3 stands in front of the queen: once it goes, the bishop takes her.
    const pin = does("c8g4", [{ kind: "pins", piece: at("knight", "f3"), to: "queen" }], "bishop");
    expect(reason("rnbqkb1r/ppp1pppp/3p1n2/8/3P4/4PN2/PPP2PPP/RNBQKB1R b KQkq - 0 1", pin)?.plain?.ideas).toEqual(pin.ideas);
    // With a bishop on e2 between them nothing is held; the bishop only comes out.
    expect(reason("rnbqkb1r/ppp1pppp/3p1n2/8/3P4/4PN2/PPP1BPPP/RNBQK2R b KQkq - 0 1", does("c8g4", [], "bishop"))?.situation).toBe("comesOut");
  });

  it("does not call a best reply an attack when it threatens nothing", () => {
    const fen = "4k3/8/2p5/3n4/8/8/8/2B1K3 b - - 0 1";
    const board: Board = { user: "black", fen, uci: "e8e7", ply: 2, reply: ["c1g5"], ideas: { ply: 2, played: null, best: null, reply: weigh(played(setup(fen), "e8e7"), does("c1g5", [{ kind: "attacksPiece", target: at("knight", "d5", "black") }, { kind: "givesCheck" }])) } };
    const swing = { kind: "evalSwing" as const, best: { kind: "cp" as const, value: 0 }, played: { kind: "cp" as const, value: 200 } };
    expect(happenings("black", "black", "mistake", [swing], board, null, null)).toEqual([]);
  });
});

describe("a pin, a pawn and the center", () => {
  it("does not call a piece pinned that leaves with a check, or takes as much as falls behind it", () => {
    const pinned = (fen: string) => holds(setup(fen)!, sq("d8"), at("knight", "d5"), "queen");
    expect(pinned("3r3k/8/8/3N4/8/8/8/3QK3 b - - 0 1")).toBe(true);
    // Ne7+ first, and the queen is safe.
    expect(pinned("3r2k1/8/8/3N4/8/8/8/3QK3 b - - 0 1")).toBe(false);
    // It takes the queen on c7.
    expect(pinned("3r3k/2q5/8/3N4/8/8/8/3QK3 b - - 0 1")).toBe(false);
  });

  it("does not speak of a pawn when the move gives check or the game is long won", () => {
    const d = does("e4e8", [{ kind: "attacksPawn", target: at("pawn", "h5", "black") }]);
    const quiet = "8/6k1/8/7p/4Q3/8/8/6K1 w - - 0 1";
    expect(reason(quiet, d)?.situation).toBe("attacks");
    expect(reason(quiet, d, course({ decided: true }))).toBeNull();
    expect(reason("6k1/8/8/7p/4Q3/8/8/6K1 w - - 0 1", d)).toBeNull();
  });

  it("speaks of the center only while there is a game to play in it", () => {
    const [fen, d] = ["4k3/8/8/8/8/8/4P3/4K3 w - - 0 1", does("e2e4", [{ kind: "takesCentre", square: "e4" }])] as const;
    expect(reason(fen, d)?.situation).toBe("centre");
    expect(reason(fen, d, course({ endgame: true }))).toBeNull();
    expect(reason(fen, d, course({ decided: true }))).toBeNull();
  });
});

describe("the two sentences about developing", () => {
  const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const PAWN = "rnbqkbnr/pppppppp/8/8/8/6P1/PPPPPP1P/RNBQKBNR w KQkq - 0 1";
  const steps: [string, string][] = [
    [START, "b1c3"], // out for the first time
    [START, "g1f3"], // the same
    [PAWN, "e2e3"], // opens the bishop's way
    ["rnbqkbnr/pppppppp/8/8/8/5NP1/PPPPPP1P/RNBQKB1R w KQkq - 0 1", "f1g2"], // castling is possible
  ];
  const board = (ply: number): Board | null => {
    const x = steps[(ply - 1) / 2];
    return x ? { user: "white", fen: x[0], uci: x[1], ply, ideas: { ply, played: does(x[1]), best: null, reply: null } } : null;
  };
  const rated: RatedMove[] = steps.map((_, i) => ({ ply: 2 * i + 1, color: "white" as const, class: "best" as const, phase: "opening" as const }));
  const read = (moves = rated, past: Parameters<typeof voiceGame>[4] = {}) => voiceGame(3, "white", moves, () => [], { coach: "mila", board, ...past }).lines;
  const kinds = (lines: Record<number, string[]>) => Object.fromEntries(Object.entries(lines).map(([ply, ids]) => [ply, ids[0].split(".")[0]]));

  it("are the two that matter most, not the first two, castling first", () => {
    expect(DEVELOPMENT).toEqual(["allowsCastling", "opensPath", "comesOut", "moreActive"]);
    expect(kinds(read())).toEqual({ 5: "opensPath", 7: "allowsCastling" });
    // Without the last move a first one is told again, and of two alike the earlier.
    expect(kinds(read(rated.slice(0, 3)))).toEqual({ 1: "comesOut", 5: "opensPath" });
  });

  it("stay with their moves when the game is opened again", () => {
    const first = read();
    expect(read(rated, { past: { said: first, last: {} } })).toEqual(first);
    // Told before by another choice: it stays.
    const early = { 1: ["comesOut.2"], 3: ["comesOut.3"] };
    expect(read(rated, { past: { said: early, last: {} } })).toEqual(early);
  });
});

describe("praise fits the class", () => {
  const PRAISE = /\b(?:well done|nicely done|well played|well spotted|good thinking|good move|good choice|good idea|good work|(?<!that's )good for you|i love|i really like|lovely|great|pleased|happy|exactly right|smart|wise)\b|look at you|nice!/i;
  const strong = [...en.coaches.mila.you.tails.praise, ...en.coaches.burl.you.tails.praise];
  const castle = { fen: "4k3/8/8/8/8/8/5PPP/4K2R w K - 0 1", d: does("e1g1", [{ kind: "castles", long: false, again: false }]) };
  const take = { fen: "4k3/8/8/3p4/8/2N5/8/4K3 w - - 0 1", d: does("c3d5", [{ kind: "takes", piece: at("pawn", "d5", "black") }]) };

  it("keeps it from moves rated only Good, in both voices", () => {
    for (const coach of ["burl", "mila"] as const)
      for (const x of [castle, take, A, B])
        for (let game = 1; game <= 40; game++) {
          const { text } = say(coach, x.fen, x.d, "good", game);
          expect(text).not.toBe("");
          expect(text).not.toMatch(PRAISE);
          for (const quip of strong) expect(text).not.toContain(quip);
        }
    const best = Array.from({ length: 40 }, (_, game) => say("mila", take.fen, take.d, "best", game).text);
    expect(best.some((t) => PRAISE.test(t))).toBe(true);
  });

  it("marks every written line that praises", () => {
    for (const id of ["takes", "takesBack", "attacks", "retreats", "protects", "castles", ...DEVELOPMENT] as const)
      for (const coach of ["burl", "mila"] as const)
        for (const l of COACH_LINES[id][coach]) if (PRAISE.test(l.text)) expect(l.when ?? [], l.text).toContain("strong");
  });
});
