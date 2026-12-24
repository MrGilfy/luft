import { describe, expect, it } from "vitest";
import { factSquares, hintFor, keyMoments, moveMarks, recaptures, sentences, summary, type Board, type Segment } from "./explain";
import type { Does, Fact, FactLine, GameIdeas, PieceAt, Trade } from "./ipc";
import type { Idea } from "./lesson";

// The uci of a move lands on the last square its SAN names (enough where no board is given).
const to = (san: string) => [...san.matchAll(/[a-h][1-8]/g)].at(-1)?.[0] ?? "a2";
const line = (san: string[], key: number, motif: number | null = null, from_ply = 22): FactLine => ({ from_ply, san, uci: san.map((x) => "a1" + to(x)), key, motif });
const p = (piece: PieceAt["piece"], square: string, color: PieceAt["color"] = "black"): PieceAt => ({ piece, square, color });
const tr = (won: PieceAt[], gave: PieceAt[] = []): Trade => ({ won, gave });
const text = (segments: Segment[]) => segments.map((s) => s.text).join("");
const white: Board = { user: "white" };
const say = (facts: Fact[], cls: string, board: Board | null = white, mover: "white" | "black" = "white") => sentences(facts, mover, cls, null, board).map((s) => text(s.segments));

const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
/** White castled short: pawns a2 b2 c2 d3 e4 f2 g2 h2. */
const CASTLED = "r1bq1rk1/pppp1ppp/2n2n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 1";
/** White's bishop on c4, not castled yet. */
const ITALIAN = "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 1";

const hanging = (piece: PieceAt, by: PieceAt): Fact => ({
  kind: "losesMaterial", amount: 3, trade: tr([piece]), piece, already: false, line: line(["x"], 0),
  motif: { kind: "hanging", piece, by, defended: false, moved: true },
});

describe("pieces in words", () => {
  it("says whose piece it is: yours, theirs, or White's when your side is unknown", () => {
    const f = hanging(p("knight", "c3", "white"), p("bishop", "b4"));
    expect(say([f], "blunder")).toEqual(["This leaves your knight unprotected, so it can be taken."]);
    expect(say([f], "blunder", { user: "black" })).toEqual(["This leaves their knight unprotected, so it can be taken."]);
    expect(say([f], "blunder", null)).toEqual(["This leaves White's knight unprotected, so it can be taken."]);
  });

  it("tells two pieces of a kind apart by their square, not by left and right", () => {
    const f = hanging(p("knight", "b1", "white"), p("bishop", "a2"));
    expect(say([f], "blunder", { user: "white", fen: START, uci: "e2e4", ply: 1 })[0]).toBe("This leaves your knight on b1 unprotected, so it can be taken.");
    expect(say([f], "blunder", { user: "black", fen: START, uci: "e2e4", ply: 1 })[0]).toBe("This leaves their knight on b1 unprotected, so it can be taken.");
  });

  it("names a pawn by where it stands: in front of the king, the front pawn, else its square", () => {
    const board: Board = { user: "white", fen: CASTLED, uci: "a1b1", ply: 15 };
    const of = (sq: string) => say([hanging(p("pawn", sq, "white"), p("knight", "f6"))], "blunder", board)[0];
    expect(of("g2")).toBe("This leaves the pawn in front of your king unprotected, so it can be taken.");
    expect(of("e4")).toBe("This leaves your front pawn unprotected, so it can be taken.");
    expect(of("a2")).toBe("This leaves your pawn on a2 unprotected, so it can be taken.");
  });

  it("says material in words: the piece, a trade of one for one, or an amount", () => {
    const loses = (amount: number, trade: Trade | null): Extract<Fact, { kind: "losesMaterial" }> => ({ kind: "losesMaterial", amount, trade, piece: p("rook", "a1", "white"), already: false, motif: null, line: line(["x"], 0) });
    expect(say([loses(5, tr([p("rook", "a1", "white")]))], "blunder")).toEqual(["This loses your rook."]);
    expect(say([loses(2, tr([p("rook", "a1", "white")], [p("bishop", "c3")]))], "blunder")).toEqual(["This loses a rook for a bishop."]);
    expect(say([loses(4, null)], "mistake")).toEqual(["This loses a piece and a pawn."]);
    expect(say([loses(1, null)], "inaccuracy")).toEqual(["This loses a pawn."]);
    expect(say([{ ...loses(3, null), line: line(["a", "b", "c"], 2) }], "mistake")).toEqual(["This loses a piece a few moves later."]);
  });
});

describe("explanation sentences", () => {
  it("says a tactic in words, with no move and no motif's name", () => {
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: tr([p("rook", "a1", "white")]), piece: p("rook", "a1", "white"), already: false, line: line(["Nc2+", "Kd1", "Nxa1"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("rook", "a1", "white"), p("king", "e1", "white")], check: true },
    };
    expect(say([fork], "blunder")).toEqual(["After this, their knight can attack your king and rook at once."]);
    const win: Fact = {
      kind: "winsMaterial", amount: 5, trade: tr([p("rook", "a8")]), piece: p("rook", "a8"), back: false, line: line(["Nc7+", "Kd7", "Nxa8"], 2, 0, 21),
      motif: { kind: "fork", by: p("knight", "c7", "white"), targets: [p("king", "e8"), p("rook", "a8")], check: true },
    };
    expect(say([win], "great")).toEqual(["This wins their rook: your knight attacks their king and rook at once."]);
    expect(sentences([win], "white", "great", null, white)[0].line).toBe(win.line);
  });

  it("tells the other tactics in words", () => {
    const can = (motif: Fact & { kind: "losesMaterial" } extends { motif: infer M } ? M : never) =>
      say([{ kind: "losesMaterial", amount: 3, trade: null, piece: p("knight", "c3", "white"), already: false, line: line(["x"], 0), motif }], "blunder")[0];
    expect(can({ kind: "pin", by: p("bishop", "b4"), pinned: p("knight", "c3", "white"), behind: p("king", "e1", "white"), absolute: true })).toBe("After this, your knight is stuck in front of your king.");
    expect(can({ kind: "skewer", by: p("bishop", "b4"), front: p("queen", "c3", "white"), behind: p("rook", "e1", "white") })).toBe("After this, their bishop can hit your queen and win your rook behind it.");
    expect(can({ kind: "trapped", piece: p("bishop", "h7", "white"), by: p("pawn", "g6") })).toBe("After this, your bishop has no way out.");
    expect(can({ kind: "removesDefender", by: p("rook", "d8"), defender: p("knight", "f3", "white"), target: p("queen", "d1", "white"), lured: false })).toBe("After this, taking your knight also wins your queen.");
    expect(can({ kind: "discoveredAttack", moved: p("knight", "d4"), by: p("bishop", "b7"), target: p("queen", "g2", "white"), check: false })).toBe("After this, one move uncovers their bishop against your queen.");
  });

  it("says mate and promotion with words for the numbers", () => {
    expect(say([{ kind: "allowsMate", moves: 1, back_rank: false, line: line(["Qh4#"], 0) }], "blunder")).toEqual(["This allows checkmate next move."]);
    expect(say([{ kind: "allowsMate", moves: 3, back_rank: false, line: line(["Qh4+"], 0) }], "blunder")).toEqual(["This allows a forced checkmate in three moves."]);
    expect(say([{ kind: "missedMate", moves: 2, back_rank: true, line: line(["Re8+"], 0) }], "miss")).toEqual(["There was checkmate in two moves: the king was shut in by its own pawns."]);
    expect(say([{ kind: "allowsPromotion", pawn: p("pawn", "b2"), square: "b1", line: line(["b1=Q"], 0) }], "blunder")).toEqual(["This lets their pawn run through and become a queen."]);
  });

  it("says nothing from the evaluation alone: no class or judgment as a sentence", () => {
    const swing = (best: number, played: number): Fact => ({ kind: "evalSwing", best: { kind: "cp", value: best }, played: { kind: "cp", value: played } });
    for (const [b, pl, cls] of [[450, 0, "mistake"], [600, 300, "mistake"], [0, -300, "blunder"], [30, -40, "inaccuracy"], [200, 0, "miss"]] as const) expect(say([swing(b, pl)], cls)).toEqual([]);
  });

  it("says a greedy capture only where the reply wins more than was taken: a fair trade is no greed", () => {
    // White's pawn takes on d5; Black's bishop on b4 can then take the knight on c3.
    const fen = "rnbqk1nr/ppp1pppp/8/3p4/1b2P3/2N5/PPPP1PPP/R1BQKBNR w KQkq - 0 3";
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 60 }, played: { kind: "cp", value: -150 } };
    const reply: Does = { uci: "b4c3", develops: null, ideas: [{ kind: "takes", piece: p("knight", "c3", "white") }], threatensMate: false };
    const board: Board = { user: "white", fen, uci: "e4d5", ply: 5, ideas: { ply: 5, played: null, best: null, reply } };
    expect(say([swing], "mistake", board)).toEqual(["Taking that pawn costs more than it gains.", "Now their bishop can take your knight on c3."]);
    // Knight for knight: the reply takes back no more than was taken.
    const trade = "r1bqkbnr/pppp1ppp/8/4p3/3nP3/2N5/PPPP1PPP/R1BQKBNR w KQkq - 0 3";
    const back: Does = { uci: "d8d4", develops: null, ideas: [{ kind: "takesBack", piece: "knight" }], threatensMate: false };
    expect(say([swing], "mistake", { user: "white", fen: trade, uci: "c3d5", ply: 5, ideas: { ply: 5, played: null, best: null, reply: back } })).toEqual([]);
    expect(say([swing], "inaccuracy", { ...board, prev: "c6d5" })).toEqual(["Now their bishop can take your knight on c3."]);
  });

  it("says a sacrifice and what it gets in one sentence", () => {
    const l = line(["Qxh7+", "Kxh7"], 1, null, 40);
    const sac: Fact = { kind: "sacrifice", piece: p("queen", "h7", "white"), line: l };
    expect(say([sac, { kind: "mates", moves: 3, back_rank: false, line: l }], "brilliant")).toEqual(["This gives up your queen on purpose, for mate."]);
    expect(say([sac, { kind: "draws", how: "stalemate", line: l }], "great")).toEqual(["This gives up your queen on purpose, for a draw."]);
  });

  it("tells the good moves plainly, and not that a move was the only one", () => {
    expect(say([{ kind: "mates", moves: 1, back_rank: false, line: line(["Qh7#"], 0) }], "great")).toEqual(["Checkmate."]);
    expect(say([{ kind: "takesBack", piece: p("bishop", "d4"), line: line(["exd4"], 0) }], "great")).toEqual(["The only good move: it takes back their bishop."]);
    const only: Fact = { kind: "onlyMove", line: line(["Kd4"], 0), reason: null, best: { kind: "cp", value: 300 }, second: { kind: "cp", value: -300 } };
    expect(say([only], "great")).toEqual([]);
    expect(say([{ kind: "winsMaterial", amount: 3, trade: null, piece: p("bishop", "e5"), motif: null, back: true, line: line(["Nxe5"], 0) }], "great")).toEqual(["This wins the material back."]);
  });

  it("tells the structure after the line as less certain", () => {
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "doubledPawns", file: "c", isolated: false }] };
    const s = sentences([pos], "white", "inaccuracy", null, white)[0];
    expect(text(s.segments)).toBe("Two of your pawns end up on one line.");
    expect(s.unsure).toBe(true);
    const passed: Fact = { kind: "positional", side: "white", hints: [{ kind: "passedPawn", file: "d" }] };
    expect(say([passed], "inaccuracy")).toEqual(["Their pawn gets a free path forward."]);
  });

  it("says at most two sentences a move, never a move, and starts each with a capital", () => {
    const f = hanging(p("knight", "c3", "white"), p("bishop", "b4"));
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -540 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "isolatedPawn", file: "d" }] };
    const missed: Fact = { kind: "missedMaterial", amount: 3, trade: null, piece: p("knight", "c6"), motif: null, line: line(["Bxc6"], 0) };
    const out = say([f, swing, pos, missed], "blunder");
    // Explanations first: the less certain remark only where room is left.
    expect(out).toEqual(["This leaves your knight unprotected, so it can be taken.", "There was a way to win a piece here."]);
    for (const s of out) {
      expect(s).not.toMatch(/\b(?:[KQRBN][a-h1-8]?x?[a-h][1-8]|O-O)/);
      expect(s[0]).toBe(s[0].toUpperCase());
    }
  });
});

describe("what a move does", () => {
  const does = (uci: string, ideas: Idea[] = [], develops: string | null = null, threatensMate = false): Does => ({ uci, develops, ideas, threatensMate });
  const at = (fen: string, uci: string, ideas: GameIdeas["played"], extra: Partial<GameIdeas> = {}): Board => ({ user: "white", fen, uci, ply: 5, ideas: { ply: 5, played: ideas, best: null, reply: null, ...extra } });

  it("says what your good move does, from its facts", () => {
    expect(say([], "best", at(START, "g1f3", does("g1f3", [], "knight")))).toEqual(["You bring your knight out."]);
    expect(say([], "best", at(ITALIAN, "e1g1", does("e1g1", [{ kind: "castles", long: false, again: false }])))).toEqual(["You castle, and your king is safe."]);
    expect(say([], "excellent", at(ITALIAN, "f3g5", does("f3g5", [{ kind: "attacksPawn", target: p("pawn", "f7") }])))).toEqual(["Your knight goes after their pawn on f7."]);
    const e4e5 = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    expect(say([], "good", at(e4e5, "b1c3", does("b1c3", [{ kind: "defends", target: p("pawn", "e4", "white") }], "knight")))).toEqual(["You bring your knight out, and it protects your front pawn."]);
    expect(say([], "best", at(ITALIAN, "d1e2", does("d1e2", [], null, true)))).toEqual(["Your queen threatens mate."]);
  });

  it("keeps quiet where no fact says what the move does, and for your opponent's moves", () => {
    expect(say([], "best", at(START, "h2h3", does("h2h3")))).toEqual([]);
    expect(say([], "best", at(START, "g1f3", does("g1f3", [], "knight")), "black")).toEqual([]);
    expect(say([], "book", at(START, "g1f3", does("g1f3", [], "knight")))).toEqual([]);
  });

  it("after a mistake with no tactic, says what the reply can do and what the better move would have done", () => {
    const fen = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -120 } };
    const board: Board = {
      user: "white", fen, uci: "f2f3", ply: 3,
      ideas: { ply: 3, played: null, best: does("g1f3", [{ kind: "attacksPawn", target: p("pawn", "e5") }], "knight"), reply: does("d8h4", [{ kind: "givesCheck" }]) },
    };
    expect(say([swing], "mistake", board)).toEqual(["Now their queen can check your king.", "Bringing your knight out was more important."]);
    const castle: Board = { ...board, fen: ITALIAN, uci: "a2a3", ideas: { ply: 3, played: null, best: does("e1g1", [{ kind: "castles", long: false, again: false }]), reply: null } };
    expect(say([swing], "inaccuracy", castle)).toEqual(["Getting your king to safety first was more important."]);
  });
});

describe("Mila's hint", () => {
  const lost = (piece: PieceAt): Fact[] => [hanging(piece, p("pawn", "d5"))];

  it("says the idea of the better move from the board, never the move", () => {
    expect(hintFor(lost(p("knight", "c3", "white")), { user: "white", fen: START, uci: "b1c3", best: "b1d2" })).toBe("otherSquare");
    expect(hintFor(lost(p("bishop", "c4", "white")), { user: "white", fen: ITALIAN, uci: "a2a3", best: "c4b3" })).toBe("moveBack");
    expect(hintFor(lost(p("bishop", "c4", "white")), { user: "white", fen: ITALIAN, uci: "a2a3", best: "c4d5" })).toBe("moveAway");
    expect(hintFor(lost(p("pawn", "e4", "white")), { user: "white", fen: ITALIAN, uci: "a2a3", best: "d2d3" })).toBe("protect");
    expect(hintFor(lost(p("pawn", "e4", "white")), { user: "white", fen: ITALIAN, uci: "a2a3", best: "h2h3" })).toBe("safer");
    expect(hintFor([{ kind: "allowsMate", moves: 2, back_rank: false, line: null }], { user: "white", fen: ITALIAN, uci: "a2a3", best: "e1g1" })).toBe("castle");
  });

  it("says nothing without a board or for a plain drop", () => {
    expect(hintFor(lost(p("knight", "c3", "white")), { user: "white" })).toBeNull();
    expect(hintFor([{ kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -90 } }], { user: "white", fen: ITALIAN, uci: "a2a3", best: "h2h3" })).toBeNull();
  });
});

describe("board marks, summaries and key moments", () => {
  it("marks what is won or lost and summarizes in a few words", () => {
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: tr([p("rook", "a1", "white")]), piece: p("rook", "a1", "white"), already: false, line: line(["Nc2+", "Kd1", "Nxa1"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("king", "e1", "white"), p("rook", "a1", "white")], check: true },
    };
    expect(summary([fork], "white", "blunder")).toBe("loses the rook to a fork");
    expect(moveMarks([fork])).toEqual({ target: "a1", by: "c2", tone: "lost" });
    expect(factSquares({ kind: "takesBack", piece: p("bishop", "d4"), line: line(["exd4"], 0) })).toEqual({ target: "d4", by: null });
    const trade: Fact = { kind: "losesMaterial", amount: 2, trade: tr([p("rook", "a1", "white")], [p("bishop", "c3")]), piece: p("rook", "a1", "white"), already: false, motif: null, line: line(["x"], 0) };
    expect(summary([trade], "white", "mistake")).toBe("loses a rook for a bishop");
    expect(summary([{ kind: "allowsMate", moves: 3, back_rank: false, line: line(["Qh4+"], 0) }], "white", "blunder")).toBe("allows mate in 3");
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 450 }, played: { kind: "cp", value: 0 } };
    expect(summary([swing], "white", "mistake")).toBe("lets the win slip");
    expect(summary([], "white", "mistake")).toBeNull();
  });

  it("tells a plain recapture by the move before it", () => {
    const prev = { uci: "c6d4", san: "Nxd4" };
    expect(recaptures({ uci: "e3d4", san: "exd4", parent: prev })).toBe(true);
    expect(recaptures({ uci: "e3e4", san: "e4", parent: prev })).toBe(false);
    expect(recaptures({ uci: "f3e5", san: "Nxe5", parent: prev })).toBe(false);
    expect(recaptures({ uci: "e3d4", san: "exd4", parent: { uci: "c6d4", san: "Nd4" } })).toBe(false);
  });

  it("leaves a Great recapture out of the key moments, the same everywhere", () => {
    const prev = { uci: "c6d4", san: "Nxd4" };
    const main = [prev, { uci: "e3d4", san: "exd4", parent: prev }, { uci: "g8f6", san: "Nf6" }];
    const moves = [
      { ply: 1, is_key_moment: true, class: "mistake" },
      { ply: 2, is_key_moment: true, class: "great" },
      { ply: 3, is_key_moment: false, class: "best" },
    ];
    expect(keyMoments(moves, main).map((x) => x.ply)).toEqual([1]);
  });
});
