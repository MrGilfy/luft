import { describe, expect, it } from "vitest";
import { factSquares, keyMoments, moveMarks, recaptures, sentences, summary, type Segment } from "./explain";
import type { Fact, FactLine, PieceAt, Trade } from "./ipc";

// The uci of a move lands on the last square its SAN names (enough for the sentences).
const to = (san: string) => [...san.matchAll(/[a-h][1-8]/g)].at(-1)?.[0] ?? "a2";
const line = (san: string[], key: number, motif: number | null = null, from_ply = 22): FactLine => ({ from_ply, san, uci: san.map((x) => "a1" + to(x)), key, motif });
const p = (piece: PieceAt["piece"], square: string, color: PieceAt["color"] = "black"): PieceAt => ({ piece, square, color });
const tr = (won: PieceAt[], gave: PieceAt[] = []): Trade => ({ won, gave });

/** A sentence as text, moves in [brackets], the key move in [*brackets*]. */
const text = (segments: Segment[]) => segments.map((s) => ("text" in s ? s.text : "better" in s ? `{${s.san}}` : s.key ? `[*${s.san}*]` : `[${s.san}]`)).join("");

describe("explanation sentences", () => {
  it("names a piece left unprotected and the capture", () => {
    const f: Fact = {
      kind: "losesMaterial", amount: 3, trade: tr([p("knight", "d4", "white")]), piece: p("knight", "d4", "white"), already: false, line: line(["exd4", "c3"], 0),
      motif: { kind: "hanging", piece: p("knight", "d4", "white"), by: p("knight", "f6"), defended: false, moved: true },
    };
    expect(text(sentences([f], "white", "blunder")[0].segments)).toBe("The knight on d4 is left unprotected: [*exd4*] takes it.");
  });

  it("says 'can be taken by' when a cheaper piece takes", () => {
    const f: Fact = {
      kind: "losesMaterial", amount: 6, trade: tr([p("queen", "c6", "white")]), piece: p("queen", "c6", "white"), already: false, line: line(["bxc6"], 0),
      motif: { kind: "hanging", piece: p("queen", "c6", "white"), by: p("pawn", "b7"), defended: true, moved: true },
    };
    expect(text(sentences([f], "white", "blunder")[0].segments)).toBe("The queen on c6 can be taken by the pawn on b7: [*bxc6*].");
  });

  it("says 'still hanging' when the move did not create the problem", () => {
    const f: Fact = {
      kind: "losesMaterial", amount: 1, trade: tr([p("pawn", "e4", "white")]), piece: p("pawn", "e4", "white"), already: true, line: line(["Nxe4"], 0),
      motif: { kind: "hanging", piece: p("pawn", "e4", "white"), by: p("knight", "f6"), defended: false, moved: false },
    };
    expect(text(sentences([f], "white", "inaccuracy")[0].segments)).toBe("The pawn on e4 is still hanging: [*Nxe4*] takes it.");
  });

  it("puts the fork move and the capture in one sentence", () => {
    const f: Fact = {
      kind: "losesMaterial", amount: 5, trade: tr([p("rook", "a1", "white")]), piece: p("rook", "a1", "white"), already: false, line: line(["Nc2+", "Kd1", "Nxa1"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("king", "e1", "white"), p("rook", "a1", "white")], check: true },
    };
    expect(text(sentences([f], "white", "blunder")[0].segments)).toBe("This allows a fork: [Nc2+] attacks the king on e1 and the rook on a1, and [*Nxa1*] wins the rook on a1.");
    expect(factSquares(f)).toEqual({ target: "a1", by: "c2" });
  });

  it("names the pinning piece when another move sets up the pin, and says 'wins it' for the pinned piece", () => {
    const f: Fact = {
      kind: "missedMaterial", amount: 3, trade: tr([p("knight", "c3", "white")]), piece: p("knight", "c3", "white"), line: line(["d4", "h4", "dxc3"], 2, 0, 21),
      motif: { kind: "pin", by: p("bishop", "b4"), pinned: p("knight", "c3", "white"), behind: p("king", "e1", "white"), absolute: true },
    };
    expect(text(sentences([f], "black", "miss")[0].segments)).toBe("Missed a pin: the knight on c3 is pinned to the king by the bishop on b4, and [*dxc3*] wins it.");
  });

  it("tells mate and promotion", () => {
    const mate: Fact = { kind: "allowsMate", moves: 2, back_rank: false, line: line(["Nxe3+", "Kh1", "Qg2#"], 2) };
    expect(text(sentences([mate], "white", "blunder")[0].segments)).toBe("This allows a forced mate in 2, ending with [*Qg2#*].");
    const one: Fact = { kind: "missedMate", moves: 1, back_rank: true, line: line(["Rxd8#"], 0) };
    expect(text(sentences([one], "white", "miss")[0].segments)).toBe("There was a back-rank mate: [*Rxd8#*].");
    const promo: Fact = { kind: "allowsPromotion", pawn: p("pawn", "a3"), square: "a1", line: line(["Rxc6", "dxc6", "a2", "Kg2", "a1=Q"], 4) };
    expect(text(sentences([promo], "white", "inaccuracy")[0].segments)).toBe("This lets the pawn on a3 through: it promotes with [*a1=Q*].");
    expect(factSquares(promo)).toEqual({ target: "a1", by: "a3" });
    const missed: Fact = { kind: "missedPromotion", pawn: p("pawn", "c6", "white"), square: "c8", line: line(["c7", "Kb7", "c8=Q+"], 2) };
    expect(text(sentences([missed], "white", "mistake")[0].segments)).toBe("Missed: the pawn on c6 could run through and promote with [*c8=Q+*].");
  });

  it("falls back to a plain sentence from the mover's evaluation", () => {
    const swing = (best: number, played: number): Fact => ({ kind: "evalSwing", best: { kind: "cp", value: best }, played: { kind: "cp", value: played } });
    // Black moves: White's +0.2 → +2.5 is Black going from −0.2 to −2.5.
    expect(text(sentences([swing(20, 250)], "black", "mistake")[0].segments)).toBe("After this the position is lost; there is no single tactic to point to.");
    expect(text(sentences([swing(450, 0)], "white", "blunder")[0].segments)).toBe("This lets a winning position slip; there is no single tactic to point to.");
    expect(text(sentences([swing(100, 10)], "white", "inaccuracy")[0].segments)).toBe("This gives away the advantage; there is no single tactic to point to.");
    expect(text(sentences([swing(-540, -410)], "black", "inaccuracy")[0].segments)).toBe("This makes the position worse; there is no single tactic to point to.");
    expect(text(sentences([swing(450, 0)], "white", "miss")[0].segments)).toBe("This lets the opponent's mistake go unpunished.");
    expect(sentences([swing(450, 0)], "white", "miss")[0].line).toBeNull();
  });

  it("tells a sacrifice and what it gets in return", () => {
    const sac: Fact = { kind: "sacrifice", piece: p("queen", "g8", "white"), line: line(["Qg8+", "Rxg8", "Nf7#"], 1, null, 21) };
    const mate: Fact = { kind: "mates", moves: 2, back_rank: false, line: line(["Qg8+", "Rxg8", "Nf7#"], 2, null, 21) };
    const said = sentences([sac, mate], "white", "brilliant").map((x) => text(x.segments));
    expect(said).toEqual(["This gives up the queen on g8: [*Rxg8*] takes it.", "In return, it forces mate in 2, ending with [*Nf7#*]."]);
    expect(summary([sac, mate], "white", "brilliant")).toBe("gives up the queen for mate in 2");
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 160 }, played: { kind: "cp", value: 150 } };
    expect(text(sentences([sac, swing], "white", "brilliant")[1].segments)).toBe(
      "It is a sacrifice for the initiative: nothing comes back within the line, but the engine rates the position +1.5 after it.",
    );
  });

  it("tells the only move and what goes wrong after the next best one", () => {
    const reason: Fact = {
      kind: "losesMaterial", amount: 5, trade: tr([p("rook", "a1", "white")]), piece: p("rook", "a1", "white"), already: false, line: line(["Qh6", "Nc2+", "Kd1", "Nxa1"], 3, 1, 21),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("king", "e1", "white"), p("rook", "a1", "white")], check: true },
    };
    const only: Fact = { kind: "onlyMove", line: reason.line, reason, best: { kind: "cp", value: 80 }, second: { kind: "cp", value: -300 } };
    expect(text(sentences([only], "white", "great")[0].segments)).toBe(
      "The only move that keeps the advantage: after [Qh6] instead, there is a fork: [Nc2+] attacks the king on e1 and the rook on a1, and [*Nxa1*] wins the rook on a1.",
    );
    const plain: Fact = { ...only, reason: null, line: line(["Qh6"], 0, null, 21), best: { kind: "cp", value: 10 } };
    expect(text(sentences([plain], "white", "great")[0].segments)).toBe("The only move that holds the position: after [*Qh6*] instead, the position would be lost.");
    expect(summary([only], "white", "great")).toBe("the only good move");
  });

  it("tells a recapture and a win, and marks what is won", () => {
    const back: Fact = { kind: "takesBack", piece: p("bishop", "d4"), line: line(["exd4"], 0) };
    expect(text(sentences([back], "white", "great")[0].segments)).toBe("The only good move: it recaptures, taking the bishop on d4.");
    const win: Fact = {
      kind: "winsMaterial", amount: 5, trade: tr([p("rook", "a8")]), piece: p("rook", "a8"), back: false, line: line(["Nc7+", "Kd7", "Nxa8"], 2, 0, 21),
      motif: { kind: "fork", by: p("knight", "c7", "white"), targets: [p("king", "e8"), p("rook", "a8")], check: true },
    };
    expect(text(sentences([win], "white", "great")[0].segments)).toBe("This sets up a fork: [Nc7+] attacks the king on e8 and the rook on a8, and [*Nxa8*] wins the rook on a8.");
    expect(summary([win], "white", "great")).toBe("wins the rook with a fork");
    expect(moveMarks([win])).toEqual({ target: "a8", by: "c7", tone: "won" });
  });

  it("summarizes mistakes in a few words", () => {
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: tr([p("rook", "a1", "white")]), piece: p("rook", "a1", "white"), already: false, line: line(["Nc2+", "Kd1", "Nxa1"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("king", "e1", "white"), p("rook", "a1", "white")], check: true },
    };
    expect(summary([fork], "white", "blunder")).toBe("loses the rook to a fork");
    expect(moveMarks([fork])).toEqual({ target: "a1", by: "c2", tone: "lost" });
    expect(summary([{ kind: "allowsMate", moves: 3, back_rank: false, line: line(["Qh4+"], 0) }], "white", "blunder")).toBe("allows mate in 3");
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 450 }, played: { kind: "cp", value: 0 } };
    expect(summary([swing], "white", "mistake")).toBe("lets the win slip");
    expect(summary([], "white", "mistake")).toBeNull();
  });

  it("names material on balance and never starts a sentence with a move", () => {
    const exchange: Fact = {
      kind: "losesMaterial", amount: 2, trade: tr([p("rook", "e4", "white")], [p("bishop", "e4")]), piece: p("rook", "e4", "white"), already: false, line: line(["Bxe4", "Rxe4"], 0),
      motif: null,
    };
    expect(text(sentences([exchange], "white", "mistake")[0].segments)).toBe("This loses the exchange: [*Bxe4*].");
    expect(summary([exchange], "white", "mistake")).toBe("loses the exchange");
    // The queens are traded on the way (Nxd8 Bxd1): what is left is the knight and the pawn.
    const fork: Fact = {
      kind: "winsMaterial", amount: 4, trade: tr([p("pawn", "f7"), p("knight", "c6")]), piece: p("knight", "c6"), back: false,
      line: line(["Nxf7", "Bg4", "Nxd8", "Bxd1", "Nxc6"], 4, 0, 13),
      motif: { kind: "fork", by: p("knight", "f7", "white"), targets: [p("queen", "d8"), p("rook", "h8")], check: false },
    };
    const said = sentences([fork], "white", "great")[0].segments;
    expect(text(said)).toBe("This sets up a fork: [Nxf7] attacks the queen on d8 and the rook on h8, and [*Nxc6*] wins the knight on c6 and the pawn on f7.");
    expect(summary([fork], "white", "great")).toBe("wins a knight and a pawn with a fork");
    expect("text" in said[0]).toBe(true);
    // Too many pieces to name: the amount.
    const many: Fact = { ...fork, amount: 7, trade: null };
    expect(text(sentences([many], "white", "great")[0].segments)).toBe("This sets up a fork: [Nxf7] attacks the queen on d8 and the rook on h8, and [*Nxc6*] wins 7 pawns' worth of material.");
  });

  it("does not name two pieces the same way", () => {
    // Both pawns are taken on b5 (Nxb5 cxb5 Bxb5+): "the pawn on b5 and the pawn on b5" says nothing.
    const f: Fact = {
      kind: "losesMaterial", amount: 2, trade: tr([p("pawn", "b5"), p("pawn", "b5")]), piece: p("pawn", "b5"), motif: null, already: false, line: line(["Nxb5", "cxb5", "Bxb5+"], 0),
    };
    expect(text(sentences([f], "black", "mistake")[0].segments)).toBe("This loses two pawns: [*Nxb5*].");
  });

  it("keeps a hanging piece first and names the rest of the trade after it", () => {
    const f: Fact = {
      kind: "winsMaterial", amount: 5, trade: tr([p("rook", "h8"), p("knight", "d5")], [p("bishop", "e3", "white")]), piece: p("rook", "h8"), back: false,
      motif: { kind: "hanging", piece: p("rook", "h8"), by: p("knight", "f7", "white"), defended: false, moved: false }, line: line(["Nxh8", "Bxd5", "Nf7"], 0),
    };
    expect(text(sentences([f], "white", "great")[0].segments)).toBe("The rook on h8 was hanging: [*Nxh8*] wins it. Along the line it also wins the knight on d5 for a bishop.");
  });

  it("names a piece given for one of another kind", () => {
    // Nxb5 Qb4+ Qxb4 Bxb4+ c3 cxb5 Bxb5+ Ke7 cxb4: the knight goes, the bishop on b4 comes back.
    const f: Fact = {
      kind: "winsMaterial", amount: 2, trade: tr([p("pawn", "b5"), p("pawn", "b5"), p("bishop", "b4")], [p("knight", "b5", "white")]), piece: p("pawn", "b5"), back: false, motif: null,
      line: line(["Nxb5", "Qb4+", "Qxb4", "Bxb4+", "c3", "cxb5", "Bxb5+", "Ke7", "cxb4"], 0, null, 19),
    };
    expect(text(sentences([f], "white", "great")[0].segments)).toBe("This wins a bishop and two pawns for a knight: [*Nxb5*].");
    expect(summary([f], "white", "great")).toBe("wins a bishop and two pawns for a knight");
  });

  it("tells a long mate by its length and the next best move from the mover's side", () => {
    const long: Fact = { kind: "allowsMate", moves: 18, back_rank: false, line: null };
    expect(text(sentences([long], "black", "blunder")[0].segments)).toBe("This loses by force: mate in 18.");
    const reason: Fact = { ...long };
    const only: Fact = { kind: "onlyMove", line: line(["g3"], 0, null, 104), reason, best: { kind: "cp", value: 0 }, second: { kind: "mate", value: 18 } };
    expect(text(sentences([only], "black", "great")[0].segments)).toBe("The only move that holds the position: after [*g3*] instead, the opponent mates by force (mate in 18).");
    // Black to move: White's −7.5 is Black's +7.5; Bd8 would leave +0.1 for White.
    const kf7: Fact = { kind: "onlyMove", line: line(["Bd8"], 0, null, 54), reason: null, best: { kind: "cp", value: -750 }, second: { kind: "cp", value: 10 } };
    expect(text(sentences([kf7], "black", "great")[0].segments)).toBe("The only move that keeps the win: after [*Bd8*] instead, the win would slip away.");
  });

  it("says the trade, what is won back, and a draw at once", () => {
    const queen: Fact = { kind: "winsMaterial", amount: 6, trade: tr([p("queen", "d2")], [p("bishop", "d2", "white")]), piece: p("queen", "d2"), back: false, line: line(["Bxd2", "Rxd2"], 0), motif: null };
    expect(text(sentences([queen], "white", "great")[0].segments)).toBe("This wins the queen on d2 for a bishop: [*Bxd2*].");
    expect(summary([queen], "white", "great")).toBe("wins the queen for a bishop");
    const regains: Fact = { kind: "winsMaterial", amount: 3, trade: tr([p("bishop", "d5")]), piece: p("bishop", "d5"), back: true, line: line(["Rxe8+", "Qxe8", "Nxd5"], 2), motif: null };
    expect(text(sentences([regains], "white", "great")[0].segments)).toBe("This wins the material back: [*Nxd5*] takes the bishop on d5.");
    expect(summary([regains], "white", "great")).toBe("wins the material back");
    // More than the one capture comes back: the whole line's material, not one piece.
    const all: Fact = { ...regains, amount: 5, trade: tr([p("knight", "e7"), p("pawn", "d7"), p("queen", "f3")], [p("rook", "d8", "white"), p("bishop", "f3", "white")]), piece: p("pawn", "d7") };
    expect(text(sentences([all], "white", "great")[0].segments)).toBe("This wins the material back: along the line it wins a queen, a knight and a pawn for a rook and a bishop.");
    const l = line(["Rxg2", "Kxg2"], 1);
    const facts: Fact[] = [
      { kind: "sacrifice", piece: p("rook", "g2", "white"), line: l },
      { kind: "draws", how: "material", line: l },
    ];
    expect(sentences(facts, "white", "brilliant").map((s) => text(s.segments))).toEqual([
      "This gives up the rook on g2: [*Kxg2*] takes it.",
      "Taking it leaves too little material to mate: the game is a draw.",
    ]);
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

  it("tells the new motifs: removing a defender, a double attack threat, a pin that breaks", () => {
    const lured: Fact = {
      kind: "losesMaterial", amount: 1, trade: tr([p("pawn", "e4", "white")]), piece: p("pawn", "e4", "white"), already: false,
      line: line(["Nxc4", "dxc4", "h6", "Nf3", "Nxe4"], 4, 0, 18),
      motif: { kind: "removesDefender", by: p("knight", "a5"), defender: p("pawn", "d3", "white"), target: p("pawn", "e4", "white"), lured: true },
    };
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: -41 }, played: { kind: "cp", value: -532 } };
    expect(sentences([lured, swing], "white", "blunder").map((x) => text(x.segments))).toEqual([
      "This allows a removal of the defender: [Nxc4] lures the pawn on d3 away (it recaptures), leaving the pawn on e4 unprotected, and [*Nxe4*] wins it.",
      "That is only part of it: the engine rates the position −5.3 after this move.",
    ]);
    expect(summary([lured, swing], "white", "blunder")).toBe("loses the pawn to a removal of the defender");
    const threat: Fact = {
      kind: "missedMaterial", amount: 1, trade: tr([p("pawn", "e5")]), piece: p("pawn", "e5"),
      line: line(["d4", "Qe6", "Nxd6+", "Qxd6", "Nxe5"], 4, 0, 19),
      motif: { kind: "threat", by: p("pawn", "d2", "white"), threat: "dxe5", targets: [p("queen", "f6"), p("bishop", "d6")] },
    };
    expect(sentences([threat, { ...swing, best: { kind: "cp", value: 449 }, played: { kind: "cp", value: 3 } }], "white", "miss").map((x) => text(x.segments))).toEqual([
      "Missed a double attack threat: [d4] threatens dxe5, which would attack the queen on f6 and the bishop on d6, and [*Nxe5*] wins the pawn on e5.",
      "That is only part of it: after the better move the engine rates the position +4.5.",
    ]);
    const pin: Fact = {
      kind: "losesMaterial", amount: 3, trade: tr([p("bishop", "h3")]), piece: p("bishop", "h3"), already: false,
      line: line(["Qxa7", "Nf6", "Qa8+", "Kd7", "Qxb7", "Qxe4", "Qc6+", "Qxc6", "bxc6+", "Kxc6", "gxh3"], 10, 5, 31),
      motif: { kind: "pinBreaks", by: p("queen", "g6"), pinned: p("pawn", "g2", "white"), behind: p("king", "g1", "white"), target: p("bishop", "h3") },
    };
    expect(text(sentences([pin], "black", "blunder")[0].segments)).toBe(
      "This allows a pin that breaks: the queen on g6 pins the pawn on g2 to the king, which is all that keeps the bishop on h3 safe; after [Qxe4] the pin is gone, and [*gxh3*] wins it.",
    );
    // The piece that takes is the one that was pinned.
    expect(factSquares(pin)).toEqual({ target: "h3", by: "g2" });
  });

  it("tells a trapped piece", () => {
    const f: Fact = {
      kind: "missedMaterial", amount: 3, trade: tr([p("bishop", "b3", "white")]), piece: p("bishop", "b3", "white"),
      line: line(["Nxe4", "dxe4", "c4", "Bxc4", "bxc4"], 4, 2, 38),
      motif: { kind: "trapped", piece: p("bishop", "b3", "white"), by: p("pawn", "c4") },
    };
    expect(text(sentences([f], "black", "miss")[0].segments)).toBe(
      "Missed a trapped piece: after [c4] the bishop on b3 is attacked and has no safe square, and [*bxc4*] wins it.",
    );
    expect(summary([f], "black", "miss")).toBe("missed a trapped piece that wins the bishop");
  });

  it("does not name the capture twice when it makes the motif itself", () => {
    const f: Fact = {
      kind: "losesMaterial", amount: 7, trade: tr([p("pawn", "h2", "white"), p("queen", "e4", "white")], [p("bishop", "h2")]), piece: p("pawn", "h2", "white"), already: false,
      line: line(["Bxh2+", "Kxh2", "Rxe4"], 0),
      motif: { kind: "discoveredAttack", moved: p("bishop", "h2"), by: p("rook", "e8"), target: p("queen", "e4", "white"), check: true },
    };
    expect(text(sentences([f], "white", "inaccuracy")[0].segments)).toBe(
      "This allows a discovered check: [*Bxh2+*] uncovers the rook on e8 against the queen on e4, and it wins the pawn on h2 and the queen on e4 for a bishop.",
    );
  });

  it("tells the structure after the line as less certain", () => {
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: -41 }, played: { kind: "cp", value: -532 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "doubledPawns", file: "c", isolated: false }, { kind: "isolatedPawn", file: "e" }, { kind: "passedPawn", file: "d" }] };
    const said = sentences([swing, pos], "white", "blunder");
    expect(said[1].unsure).toBe(true);
    expect(text(said[1].segments)).toBe("After the line, White is left with doubled pawns on the c-file and an isolated e-pawn, and Black gets a passed d-pawn.");
    const only: Fact = { kind: "positional", side: "black", hints: [{ kind: "bishopPair" }] };
    expect(text(sentences([swing, only], "black", "mistake")[1].segments)).toBe("White gets the bishop pair.");
    const file: Fact = { kind: "positional", side: "white", hints: [{ kind: "passedPawn", file: "d" }, { kind: "openFile", file: "c" }] };
    expect(text(sentences([swing, file], "white", "mistake")[1].segments)).toBe("Black gets a passed d-pawn and the open c-file.");
    expect(summary([swing, pos], "white", "blunder")).toBe("the position is now lost");
  });
});
