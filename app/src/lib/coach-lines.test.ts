import { describe, expect, it } from "vitest";
import { voiceGame, type CoachId, type Past, type RatedMove } from "./coach";
import { fate, happenings, memories, secure, type Trait } from "./coach-truth";
import { played, sentenceCount, setup, textOf, type Board } from "./explain";
import { COACH_LINES, MEMORY_LINES, type LineSet } from "./i18n/coach-lines";
import type { Does, Fact, FactLine, PieceAt } from "./ipc";

// Every position here is made up for its test.

const COACHES = ["burl", "mila"] as const;
const piece = (name: PieceAt["piece"], square: string, color: PieceAt["color"] = "white"): PieceAt => ({ piece: name, square, color });
const line = (uci: string[], key: number, motif: number | null = null): FactLine => ({ from_ply: 2, san: uci, uci, key, motif });
const loses = (p: PieceAt, l: FactLine, motif: Extract<Fact, { kind: "losesMaterial" }>["motif"] = null): Fact => ({ kind: "losesMaterial", amount: 3, trade: null, piece: p, motif, already: false, line: l });
const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 40 }, played: { kind: "cp", value: -160 } };
const does = (uci: string, ideas: Does["ideas"]): Does => ({ uci, develops: null, ideas, threatensMate: false });

/** White's knight steps where the rook takes it for nothing. */
const HANGING: { board: Board; facts: Fact[] } = {
  board: { user: "white", fen: "3rk3/8/8/8/8/5N2/8/4K3 w - - 0 1", uci: "f3d4", ply: 1 },
  facts: [loses(piece("knight", "d4"), line(["d8d4"], 0), { kind: "hanging", piece: piece("knight", "d4"), by: piece("rook", "d8", "black"), defended: false, moved: true })],
};
/** White's rook goes to a1: a knight forks king and rook, and the rook falls on the third half-move. */
const FORK: { board: Board; facts: Fact[] } = {
  board: { user: "white", fen: "4k3/8/8/8/1n6/8/R7/4K3 w - - 0 1", uci: "a2a1", ply: 1 },
  facts: [
    loses(piece("rook", "a1"), line(["b4c2", "e1d1", "c2a1"], 2, 0), {
      kind: "fork", by: piece("knight", "c2", "black"), targets: [piece("king", "e1"), piece("rook", "a1")], check: true,
    }),
  ],
};

const at = (x: { board: Board; facts: Fact[] }, cls: RatedMove["class"] = "blunder") => happenings("white", "white", cls, x.facts, x.board, null, null);
const traits = (x: { board: Board; facts: Fact[] }) => [...at(x)[0].traits].sort();

/** Everything a coach could say about one move, over many games. */
function possible(coach: CoachId, x: { board: Board; facts: Fact[] }, cls: RatedMove["class"] = "blunder"): Set<string> {
  const out = new Set<string>();
  for (let game = 1; game <= 80; game++) {
    const v = voiceGame(game, "white", [{ ply: 1, color: "white", class: cls }], () => x.facts, { coach, board: (ply) => (ply === 1 ? x.board : null) });
    for (const id of v.lines[1] ?? []) out.add(id);
  }
  return out;
}

describe("the coaches' written lines", () => {
  const sets = [...Object.entries(COACH_LINES), ...Object.entries(MEMORY_LINES)] as [string, LineSet][];

  it("are at least five for every situation and coach, each with an id of its own and no line twice", () => {
    for (const coach of COACHES) {
      const texts = sets.flatMap(([, s]) => s[coach].map((l) => l.text));
      expect(new Set(texts).size).toBe(texts.length);
      for (const [name, s] of sets) {
        expect(s[coach].length, `${coach} ${name}`).toBeGreaterThanOrEqual(5);
        expect(new Set(s[coach].map((l) => l.id)).size, `${coach} ${name}`).toBe(s[coach].length);
      }
    }
  });

  it("change nothing but the piece, name no square, and Mila stays short", () => {
    for (const [name, s] of sets)
      for (const coach of COACHES)
        for (const { text } of s[coach]) {
          expect(text.replaceAll("{p}", "knight"), text).not.toMatch(/[{}]|\b[a-h][1-8]\b/);
          expect(text, text).toMatch(/^[A-Z{].*[.!?]$/);
          if (coach === "burl") expect(text, text).not.toContain("!");
          else {
            expect((text.match(/!/g) ?? []).length, text).toBeLessThanOrEqual(1);
            expect(sentenceCount(text), `${name}: ${text}`).toBeLessThanOrEqual(2);
            expect(text.split(/\s+/).length, text).toBeLessThanOrEqual(18);
          }
        }
  });

  it("ask for a piece that really falls wherever they say it is lost", () => {
    const names = (s: LineSet, l: { text: string; when?: readonly Trait[] }) => l.text.includes("{p}") && ![...(s.when ?? []), ...(l.when ?? [])].some((t) => t === "falls" || t === "later");
    for (const situation of ["hanging", "tactic", "missedFree", "missedTactic", "theyHang", "theyMissed"] as const)
      for (const coach of COACHES) expect(COACH_LINES[situation][coach].filter((l) => names(COACH_LINES[situation], l)), situation).toEqual([]);
  });
});

describe("what is true on the board", () => {
  it("tells a piece taken at once for nothing from one that falls later", () => {
    expect(at(HANGING)[0].situation).toBe("hanging");
    expect(traits(HANGING)).toEqual(expect.arrayContaining(["atOnce", "falls", "far", "noGuard", "soon"]));
    expect(at(FORK)[0].situation).toBe("tactic");
    expect(traits(FORK)).toEqual(expect.arrayContaining(["falls", "fork", "later", "named", "starts", "two"]));
    expect(traits(FORK)).not.toContain("atOnce");
  });

  it("never says one move is enough when the piece falls only later", () => {
    const said = possible("burl", FORK);
    expect(said).toContain("tactic.5"); // "It isn't obvious yet …"
    expect(said).not.toContain("tactic.3"); // "It takes them one good move …"
    expect([...possible("mila", FORK)].sort()).toEqual(["tactic.1", "tactic.2"]); // the fork by its name
  });

  it("names no piece the line does not take", () => {
    // The same fork, but the line ends before the rook falls, and another where a pawn falls instead.
    const cut = { ...FORK, facts: [loses(piece("rook", "a1"), line(["b4c2", "e1d1"], 1))] };
    expect(traits(cut)).not.toContain("falls");
    for (const coach of COACHES) expect(possible(coach, cut).size).toBe(0);
    const pawn = {
      board: { user: "white" as const, fen: "4k3/8/8/8/1n6/3P4/R7/4K3 w - - 0 1", uci: "a2a1", ply: 1 },
      facts: [loses(piece("rook", "a1"), line(["b4d3"], 0))],
    };
    for (const coach of COACHES)
      for (const id of possible(coach, pawn)) {
        const l = COACH_LINES.tactic[coach].find((x) => `tactic.${x.id}` === id)!;
        expect(l.text).not.toContain("{p}");
      }
    expect(possible("burl", pawn).size).toBeGreaterThan(0);
  });

  it("follows a piece that moves on, and counts what comes back for it", () => {
    const pos = setup("4k3/8/8/3p4/8/2N5/8/3RK3 w - - 0 1")!;
    // The knight takes a guarded pawn … here nothing takes it.
    expect(fate(pos, ["c3d5", "e8e7"], 18)).toEqual({ taken: -1, loss: 0, end: -1 });
    // A guarded knight taken by a rook, the rook taken back: no loss.
    const trade = setup("3rk3/8/8/8/3N4/8/8/3RK3 b - - 0 1")!;
    expect(fate(trade, ["d8d4", "d1d4"], 27)).toMatchObject({ taken: 0, loss: -2 });
    expect(secure(trade, 27)).toBe(true);
  });

  it("speaks of a piece that needed help only when it was in danger and another one moved", () => {
    const needs = (fen: string, uci: string) => {
      const board: Board = { user: "white", fen, uci, ply: 1, ideas: { ply: 1, played: null, reply: null, best: does("c3e2", [{ kind: "retreats", piece: piece("knight", "e2") }]) } };
      return happenings("white", "white", "mistake", [swing], board, null, null).find((h) => h.situation === "needsHelp");
    };
    // A pawn attacks the knight on c3, and the king moves.
    expect([...needs("4k3/8/8/8/1p6/2N5/8/4K3 w - - 0 1", "e1f1")!.traits]).toEqual(expect.arrayContaining(["threatened", "otherPiece", "stillThreatened"]));
    // Nothing attacks it: no line may say it was in trouble.
    const calm = needs("4k3/8/1p6/8/8/2N5/8/4K3 w - - 0 1", "e1f1")!;
    expect(calm.traits.has("threatened")).toBe(false);
  });
});

describe("mates, trades and gifts", () => {
  const KINGS = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
  const said = (coach: CoachId, x: { board: Board; facts: Fact[] }, cls?: RatedMove["class"]) => [...possible(coach, x, cls)];

  it("say one move or a king behind its own pawns only where it is so", () => {
    const mate = (moves: number, back_rank: boolean) => ({ board: { user: "white", fen: KINGS, uci: "e1f1", ply: 1 } as Board, facts: [{ kind: "allowsMate", moves, back_rank, line: null } as Fact] });
    for (const coach of COACHES)
      for (const [moves, back] of [[1, false], [3, true], [3, false]] as const) {
        const lines = COACH_LINES.allowsMate[coach].filter((l) => said(coach, mate(moves, back)).includes(`allowsMate.${l.id}`));
        expect(lines.length).toBeGreaterThanOrEqual(3);
        for (const l of lines) for (const t of l.when ?? []) expect({ one: moves === 1, backRank: back }[t as "one" | "backRank"], l.text).toBe(true);
      }
  });

  it("tell a threat that was there before from a new one", () => {
    const lost = { ...loses(piece("knight", "c3"), line(["b4c3"], 0)), already: true } as Fact;
    const fen = "4k3/8/8/8/1p6/2N5/8/4K3 w - - 0 1";
    expect(at({ board: { user: "white", fen, uci: "e1f1", ply: 1 }, facts: [lost] })[0].situation).toBe("ignoredThreat");
    // Only the pawn's step attacks it: nothing was ignored.
    expect(at({ board: { user: "white", fen: "4k3/8/1p6/8/8/2N5/8/4K3 w - - 0 1", uci: "e1f1", ply: 1 }, facts: [lost] }).map((h) => h.situation)).not.toContain("ignoredThreat");
  });

  it("tell a guarded queen that a bishop takes as a bad trade", () => {
    const motif = { kind: "hanging", piece: piece("queen", "d4"), by: piece("bishop", "g7", "black"), defended: true, moved: true } as const;
    const x: { board: Board; facts: Fact[] } = { board: { user: "white", fen: "6k1/6b1/8/8/8/4P3/3Q4/6K1 w - - 0 1", uci: "d2d4", ply: 1 }, facts: [loses(piece("queen", "d4"), line(["g7d4", "e3d4"], 0), motif)] };
    const [h] = at(x);
    // "They give up less for it" is no sacrifice: no box explains one.
    for (let game = 1; game <= 40; game++) {
      const v = voiceGame(game, "white", [{ ply: 1, color: "white", class: "blunder" }], () => x.facts, { coach: "mila", board: (ply) => (ply === 1 ? x.board : null) });
      expect((v.notes.get(1) ?? []).map((n) => n.term)).not.toContain("sacrifice");
    }
    expect([h.situation, h.traits.has("takesBack"), h.traits.has("byPawn")]).toEqual(["badTrade", true, false]);
  });

  it("call a capture greedy only when more is lost than taken, and no recapture", () => {
    const board: Board = { user: "white", fen: "1r4k1/1p6/8/8/8/5Q2/8/6K1 w - - 0 1", uci: "f3b7", ply: 1, reply: ["b8b7"] };
    const kinds = (b: Board) => at({ board: b, facts: [swing] }).map((h) => h.situation);
    expect(kinds(board)).toContain("grab");
    expect(kinds({ ...board, prev: "a8b7" })).not.toContain("grab");
    expect(kinds({ ...board, reply: ["g8h8"] })).not.toContain("grab");
  });

  it("call a sacrifice what is really given up, not a trade of queens", () => {
    const gives = (p: PieceAt, l: string[]): Fact[] => [{ kind: "sacrifice", piece: p, line: line(l, 1) }, swing];
    const trade = { board: { user: "white", fen: "r2q2k1/8/8/8/1B6/8/P3Q3/6K1 w - - 0 1", uci: "e2e7", ply: 1 } as Board, facts: gives(piece("queen", "e7"), ["e2e7", "d8e7", "b4e7", "a8a2"]) };
    const rook = { board: { user: "white", fen: "6k1/5p2/8/8/8/8/8/5RK1 w - - 0 1", uci: "f1f7", ply: 1 } as Board, facts: gives(piece("rook", "f7"), ["f1f7", "g8f7"]) };
    for (const coach of COACHES) {
      expect(said(coach, trade, "brilliant").filter((x) => /sacrifice/.test(x))).toEqual([]);
      expect(said(coach, rook, "brilliant").every((x) => x.startsWith("sacrifice."))).toBe(true);
      expect(said(coach, rook, "brilliant").length).toBeGreaterThanOrEqual(5);
    }
  });

  it("say their sacrifice is for the attack only when the line shows one", () => {
    const run = (san: string[]) => {
      const facts: Fact[] = [{ kind: "sacrifice", piece: piece("rook", "f7"), line: { ...line(["f1f7", "g8f7"], 1), san } }, swing];
      const board: Board = { user: "black", fen: "6k1/5p2/8/8/8/8/8/5RK1 w - - 0 1", uci: "f1f7", ply: 1 };
      return voiceGame(1, "black", [{ ply: 1, color: "white", class: "brilliant" }], () => facts, { coach: "burl", board: (ply) => (ply === 1 ? board : null) }).said.size;
    };
    expect(run(["Rxf7", "Kxf7"])).toBe(0);
    expect(run(["Rxf7", "Kxf7", "Qh5+"])).toBe(1);
  });

  it("speak of the queen taken, not of a mate far away", () => {
    const take = (moves: number) => at({ board: { user: "white", fen: "4k3/8/8/3q4/8/2N5/8/4K3 w - - 0 1", uci: "c3d5", ply: 1 }, facts: [{ kind: "mates", moves, back_rank: false, line: line(["c3d5"], 0) }] }, "best").map((h) => h.situation);
    expect(take(9)).toEqual(["takes"]);
    expect(take(3)).toEqual([]);
  });

  it("say after their mistake that your move is still to come only when the game goes on", () => {
    const next = (goesOn: boolean) => {
      const ids = new Set<string>();
      for (let game = 1; game <= 80; game++) {
        const board = (ply: number): Board | null => (ply === 1 ? { user: "black", fen: KINGS, uci: "e1f1", ply } : ply === 2 && goesOn ? { user: "black", fen: "4k3/8/8/8/8/8/8/5K2 b - - 1 1", uci: "e8e7", ply } : null);
        for (const id of voiceGame(game, "black", [{ ply: 1, color: "white", class: "blunder" }], () => [swing], { coach: "burl", board }).lines[1] ?? []) ids.add(id);
      }
      return [...ids].sort();
    };
    expect(next(true)).toEqual(COACH_LINES.theirSlip.burl.map((l) => `theirSlip.${l.id}`).sort());
    expect(next(false)).toEqual(["theirSlip.1", "theirSlip.4", "theirSlip.6"]);
  });
});

describe("a coach over the games", () => {
  /** Captures of yours in a row, one situation. */
  const START = "4k3/8/8/3p4/8/2N5/8/4K3 w - - 0 1";
  const taking = (ply: number): Board => ({ user: "white", fen: START, uci: "c3d5", ply, ideas: { ply, best: null, reply: null, played: does("c3d5", [{ kind: "takes", piece: piece("pawn", "d5", "black") }]) } });
  const moves = (n: number): RatedMove[] => Array.from({ length: n }, (_, i) => ({ ply: 2 * i + 1, color: "white" as const, class: "best" as const }));
  const run = (game: number, n: number, past: Past, coach: CoachId = "burl") => voiceGame(game, "white", moves(n), () => [], { coach, board: (ply) => (ply % 2 ? taking(ply) : null), past });

  it("never says a line twice in a game, and keeps quiet when all are said", () => {
    for (const coach of COACHES) {
      const v = run(3, 14, { said: {}, last: {} }, coach);
      const ids = Object.values(v.lines).flat();
      // Rated Best: the lines for a move rated Good stay out.
      const fitting = COACH_LINES.takes[coach].filter((l) => !(l.when ?? []).includes("modest")).length;
      expect(fitting).toBeLessThan(14);
      expect(new Set(ids).size).toBe(fitting);
      expect(ids).toHaveLength(fitting);
      expect(v.said.size).toBe(fitting);
    }
  });

  it("takes the lines first that were not said for longest", () => {
    const last = { "takes.1": 9, "takes.2": 4, "takes.3": 7, "takes.4": 2, "takes.6": 5, "takes.7": 10, "takes.8": 11, "takes.9": 12, "takes.10": 13 };
    const v = run(11, 6, { said: {}, last });
    expect(moves(6).map((x) => v.lines[x.ply][0])).toEqual(["takes.5", "takes.4", "takes.2", "takes.6", "takes.3", "takes.1"]);
  });

  it("says the same at the same move when the game is opened again, whatever was said since", () => {
    for (let game = 1; game <= 20; game++) {
      const first = run(game, 5, { said: {}, last: { "takes.2": 3 } });
      const later = run(game, 5, { said: first.lines, last: { "takes.1": 40, "takes.4": 41, "takes.5": 2 } });
      expect(later.lines).toEqual(first.lines);
      expect([...later.said].map(([ply, s]) => [ply, s.map(textOf)])).toEqual([...first.said].map(([ply, s]) => [ply, s.map(textOf)]));
    }
  });

  it("changes nothing without a coach", () => {
    const v = voiceGame(5, "white", moves(3), () => [], { coach: null, board: (ply) => (ply % 2 ? taking(ply) : null) });
    expect(v.lines).toEqual({});
    expect([...v.said.values()].map((s) => textOf(s[0]))).toEqual(Array(3).fill("Your knight takes their pawn."));
  });

  it("marks the piece a line means where there are two of its kind", () => {
    const board = (fen: string): Board => ({ user: "white", fen, uci: "c1b2", ply: 1, ideas: { ply: 1, best: null, reply: null, played: does("c1b2", [{ kind: "attacksPiece", target: piece("knight", "e5", "black") }]) } });
    const marks = (fen: string) => voiceGame(1, "white", moves(1), () => [], { coach: "burl", board: (ply) => (ply === 1 ? board(fen) : null) }).marks.get(1);
    expect(marks("4k3/8/8/4n3/8/8/8/2B1K3 w - - 0 1")).toBeUndefined();
    expect(marks("n3k3/8/8/4n3/8/8/8/2B1K3 w - - 0 1")).toEqual({ square: "e5", yours: false });
  });
});

describe("what a coach remembers over a game", () => {
  /** A game from a position: the boards and moves, White's all blunders, Black's all best. */
  function game(fen: string, uci: string[]) {
    let pos = setup(fen)!;
    const boards: Board[] = [];
    const fens: string[] = [fen];
    for (const [i, u] of uci.entries()) {
      boards.push({ user: "white", fen: fens[i], uci: u, ply: i + 1 });
      pos = played(pos, u)!;
      fens.push(fenOf(pos));
    }
    const rated: RatedMove[] = uci.map((_, i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", class: i % 2 ? "best" : "blunder" }));
    return { board: (ply: number) => boards[ply - 1] ?? null, rated };
  }
  const fenOf = (pos: NonNullable<ReturnType<typeof setup>>) => {
    const rows: string[] = [];
    const letter = { pawn: "p", knight: "n", bishop: "b", rook: "r", queen: "q", king: "k" };
    for (let r = 7; r >= 0; r--) {
      let row = "";
      for (let f = 0; f < 8; f++) {
        const x = pos.board.get(r * 8 + f);
        row += x ? (x.color === "white" ? letter[x.role].toUpperCase() : letter[x.role]) : "1";
      }
      rows.push(row);
    }
    return `${rows.join("/")} ${pos.turn[0]} - - 0 1`;
  };

  /** The rook takes a knight, the other knight and the bishop, nothing takes back. */
  const THREE = game("r6k/8/8/8/N1N1B3/8/8/7K w - - 0 1", ["h1g1", "a8a4", "g1h1", "a4c4", "h1g1", "c4e4"]);

  it("counts the pieces taken for free, not what the engine only threatens", () => {
    const events = memories("white", THREE.rated, () => [], THREE.board);
    expect(events).toEqual([{ kind: "third", ply: 6, piece: "bishop" }, { kind: "sameKind", ply: 4, piece: "knight" }]);
    // Two of them only: no third piece.
    expect(memories("white", THREE.rated.slice(0, 5), () => [], THREE.board).map((e) => e.kind)).toEqual(["sameKind"]);
    // A guarded knight is a trade, not a gift.
    const guarded = game("r6k/8/8/8/N1N1B3/1P6/8/7K w - - 0 1", ["h1g1", "a8a4", "g1h1", "a4c4", "h1g1", "c4e4"]);
    expect(memories("white", guarded.rated, () => [], guarded.board)).toEqual([]);
  });

  it("says one such line a game at most, after the move that made it true", () => {
    for (const coach of COACHES)
      for (let id = 1; id <= 12; id++) {
        const v = voiceGame(id, "white", THREE.rated, () => [], { coach, board: THREE.board });
        const said = Object.entries(v.lines).flatMap(([ply, ids]) => ids.filter((x) => x.startsWith("memory.")).map((x) => `${ply} ${x.split(".")[1]}`));
        expect(said).toEqual(["6 third"]);
      }
  });

  const mine = (classes: RatedMove["class"][], ep: [number, number][] = []): RatedMove[] =>
    classes.map((cls, i) => ({ ply: 2 * i + 1, color: "white", class: cls, ep_before: ep[i]?.[0] ?? 0.5, ep_after: ep[i]?.[1] ?? 0.5 }));
  const none = () => null;

  it("remembers the second mate missed, at the second", () => {
    const mate: Fact = { kind: "missedMate", moves: 3, back_rank: false, line: null };
    const ms = mine(["miss", "good", "miss", "miss"]);
    const facts = (ply: number) => (ply === 3 ? [] : [mate]);
    expect(memories("white", ms, facts, none)).toEqual([{ kind: "mateTwice", ply: 5, piece: null }]);
    expect(memories("white", ms.slice(0, 2), facts, none)).toEqual([]);
  });

  it("remembers a comeback from a lost position, not over a mate on the board", () => {
    const ms = mine(["best", "best", "great"], [[0.08, 0.08], [0.3, 0.3], [0.7, 0.8]]);
    expect(memories("white", ms, () => [], none)).toEqual([{ kind: "comeback", ply: 5, piece: null }]);
    const mates: Fact = { kind: "mates", moves: 1, back_rank: false, line: null };
    expect(memories("white", ms, (ply) => (ply === 5 ? [mates] : []), none)).toEqual([]);
    expect(memories("white", mine(["best", "best"], [[0.2, 0.2], [0.7, 0.7]]), () => [], none)).toEqual([]);
  });

  it("remembers three strong moves only right after a mistake, and not in every game", () => {
    const ms = mine(["mistake", "best", "excellent", "best", "best"]);
    expect(memories("white", ms, () => [], none)).toEqual([{ kind: "goodRun", ply: 7, piece: null }]);
    expect(memories("white", mine(["mistake", "best", "good", "best", "best"]), () => [], none)).toEqual([]);
    const said = Array.from({ length: 60 }, (_, id) => voiceGame(id, "white", ms, () => [], { coach: "mila", board: none }).lines[7]).filter(Boolean);
    expect(said.length).toBeGreaterThan(5);
    expect(said.length).toBeLessThan(35);
  });
});
