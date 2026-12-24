// Sample answers for design checks in a plain browser (`npm run dev`, then `?mock`). Only
// loaded in development builds; the desktop app never uses it. Names are fictional; the
// moves are those of a public Lichess game.

import { Chess } from "chessops/chess";
import { makeFen, parseFen } from "chessops/fen";
import { makeSan, parseSan } from "chessops/san";
import { makeUci, parseUci } from "chessops/util";
import { mockInsights } from "./mockInsights";
import { MOCK_LESSONS } from "./mockLesson";
import { MOCK_EXPLORER, MOCK_EXPLORER_MONTH } from "./mockExplorer";
import { mockCards, mockFinish, mockLearn, mockLearned, mockOpening, mockPlayOn, mockSearch, mockUnlearn } from "./mockOpenings";
import type { ExplorerAnswer, ExplorerBand, ExplorerStatus, LearnedAttempt, NewLine, RatingLine, Side } from "./ipc";
import type { AnalysisStatus, DrillInfo, DrillStart, EndgameMoveReply, EndgameScanStatus, EndgameTablesStatus, LichessDbStatus, RatingView, Fact, FactLine, GameDetail, MoveFacts, PieceAt, GamePage, GameRow, MoveReview, Settings, StoredReview, PuzzleItem, RunInfo, RunMode, RunRecord, RunSaved, RunSummary, SetInfo, Summary, SyncStatus, Theme } from "./ipc";

const MOVES =
  "b4 g6 Bb2 Nf6 e3 Bg7 Nf3 O-O c4 d6 Be2 e5 d3 Re8 O-O a5 a3 axb4 axb4 Rxa1 Bxa1 Na6 Qb3 e4 dxe4 Nxe4 Bxg7 Kxg7 Nc3 Nxc3 Qxc3+ Qf6 Qa3 c5 bxc5 dxc5 Qa5 Bd7 h3 Bc6 Qb6 Re6 Qa5 Rd6 Rd1 Rxd1+ Bxd1 Qb2 Qd2 Qa1 Kh2 Nb4 Qd6 Qf6 Qxc5 Nd3 Qd4 Nxf2 Qxf6+ Kxf6 Be2 Ne4 Nd4 Ke5 g4 Nc3 Bd3 Nd1 Nc2 Be4 Bxe4 Kxe4 Kg3 Nxe3 Na3 b6 Nb5 Nxc4 Nc7 Nd6".split(" ");
/** UCI of the sample moves, replayed with chessops. */
const UCIS: string[] = (() => {
  const pos = Chess.default();
  return MOVES.map((san) => {
    const move = parseSan(pos, san)!;
    pos.play(move);
    return makeUci(move);
  });
})();
const CLOCKS = MOVES.map((_, i) => 180_000 - Math.floor(i / 2) * 3_900 - (i % 2) * 1_700);
const OPPONENTS = ["kaspar_n", "Brettspieler88", "quietbishop", "lena_k", "Fischfutter", "ZugzwangZebra", "nimzo_fan"];

function rows(): GameRow[] {
  const out: GameRow[] = [];
  let t = Date.now() - 20 * 60_000;
  for (let i = 0; i < 60; i++) {
    const outcome = (["win", "loss", "win", "draw", "loss"] as const)[i % 5];
    const color = i % 2 === 0 ? "black" : "white";
    const source = (["lichess", "chesscom", "lichess", "pgn"] as const)[i % 4];
    const me = { name: "luftmensch", rating_before: 1810 + (i % 7), rating_after: 1810 + (i % 7) + (outcome === "win" ? 6 : outcome === "loss" ? -7 : 0), rating_before_estimated: false };
    const opp = { name: OPPONENTS[i % OPPONENTS.length], rating_before: 1780 + ((i * 37) % 120), rating_after: 1780 + ((i * 37) % 120), rating_before_estimated: source === "chesscom" };
    const won = outcome === "win";
    const whiteWins = (color === "white") === won;
    out.push({
      id: i + 1,
      source,
      url: source === "pgn" ? null : "https://lichess.org/L07dBpjM",
      variant: "standard",
      rated: true,
      time_class: (["blitz", "bullet", "rapid", "blitz"] as const)[i % 4],
      time_control: null,
      base_s: [180, 60, 600, 300][i % 4],
      increment_s: [0, 0, 5, 2][i % 4],
      days_per_turn: null,
      white: color === "white" ? me : opp,
      black: color === "black" ? me : opp,
      user_color: source === "pgn" && i % 8 === 3 ? null : color,
      outcome: source === "pgn" && i % 8 === 3 ? null : outcome,
      result: outcome === "draw" ? "1/2-1/2" : whiteWins ? "1-0" : "0-1",
      termination: outcome === "draw" ? "repetition" : "resignation",
      eco: "A00",
      opening_name: "Polish Opening: King's Indian Variation",
      played_at: t,
      date_precision: "time",
      ply_count: MOVES.length,
      analysis: i === 0 ? "running" : i < 3 ? "queued" : i % 9 === 5 ? null : i % 7 === 4 ? "outdated" : "done",
      user_accuracy: i < 3 || i % 9 === 5 ? null : 62 + ((i * 37) % 330) / 10,
      vs_computer: i === 4,
    });
    t -= (i % 3 === 0 ? 9 : 1.5) * 3_600_000;
  }
  return out;
}

const ALL = rows();

/** An invented review of the sample game: a smooth evaluation with a few mistakes. */
function mockReview(): StoredReview {
  const classes: Record<number, MoveReview["class"]> = { 1: "book", 2: "book", 3: "book", 4: "book", 17: "blunder", 23: "inaccuracy", 30: "great", 41: "mistake", 52: "miss", 60: "brilliant", 67: "inaccuracy" };
  let ev = 20;
  const whitePov: number[] = [20];
  MOVES.forEach((_, i) => {
    const ply = i + 1;
    if (classes[ply] === "blunder") ev -= 280;
    else if (classes[ply] === "mistake") ev += 150;
    else if (classes[ply] === "inaccuracy") ev += ply % 2 ? -60 : 60;
    else if (classes[ply] === "miss") ev -= 120;
    else ev += ply % 2 ? -12 : 10;
    whitePov.push(ev);
  });
  const lines = whitePov.map((v, ply) => [
    { score: { kind: "cp" as const, value: ply % 2 === 0 ? v : -v }, pv: UCIS.slice(ply, ply + 6), depth: 23 },
  ]);
  // Two mistakes have a better line of their own (Stockfish's), the others the game's moves.
  const better: Record<number, string[]> = {
    17: ["b4a5", "a8a5", "e1g1", "e5e4", "f3d4", "c7c5", "d4b3", "a5a8"],
    41: ["f1b1", "f6d8", "a5d8", "e8d8", "f3e5", "c6e4", "b1b6", "d8e8"],
  };
  for (const [ply, pv] of Object.entries(better)) lines[Number(ply) - 1][0].pv = pv;
  const moves: MoveReview[] = MOVES.map((_, i) => {
    const ply = i + 1;
    const cls = classes[ply] ?? (ply % 5 === 0 ? "excellent" : ply % 7 === 0 ? "good" : "best");
    return {
      ply, color: ply % 2 ? "white" : "black", best_uci: better[ply]?.[0] ?? UCIS[i], ep_before: 0.5, ep_after: 0.45,
      ep_loss: ["blunder", "mistake", "miss", "inaccuracy"].includes(cls) ? 0.15 : 0, class: cls, is_only_move: cls === "great",
      is_key_moment: ["blunder", "mistake", "miss", "brilliant", "great"].includes(cls), accuracy: 90, phase: ply < 20 ? "opening" : "middlegame",
    };
  });
  return {
    analysis_id: 1, status: "done", lines,
    review: {
      moves,
      players: [
        { color: "white", accuracy: 84.6, accuracy_opening: 95, accuracy_middlegame: 80, accuracy_endgame: null },
        { color: "black", accuracy: 77.2, accuracy_opening: 93, accuracy_middlegame: 71, accuracy_endgame: null },
      ],
      middlegame_ply: 20, endgame_ply: null,
    },
  };
}

/** Invented explanations for the sample game's problem moves (design checks only). */
function mockExplanations(): MoveFacts[] {
  const line = (from: number, key: number, motif: number | null = null, n = 6): FactLine => ({
    from_ply: from, san: MOVES.slice(from - 1, from - 1 + n), uci: UCIS.slice(from - 1, from - 1 + n), key, motif,
  });
  const p = (piece: PieceAt["piece"], square: string, color: PieceAt["color"]): PieceAt => ({ piece, square, color });
  const swing = (best: number, played: number): Fact => ({ kind: "evalSwing", best: { kind: "cp", value: best }, played: { kind: "cp", value: played } });
  return [
    {
      ply: 17,
      facts: [{
        kind: "losesMaterial", amount: 1, trade: { won: [p("pawn", "b4", "white")], gave: [] }, piece: p("pawn", "b4", "white"), already: false, line: line(18, 0),
        motif: { kind: "hanging", piece: p("pawn", "b4", "white"), by: p("pawn", "a5", "black"), defended: true, moved: false },
      }],
    },
    { ply: 23, facts: [swing(40, -20), { kind: "positional", side: "black", hints: [{ kind: "doubledPawns", file: "f", isolated: false }, { kind: "passedPawn", file: "a" }] }] },
    {
      ply: 41,
      facts: [
        {
          kind: "losesMaterial", amount: 5, trade: { won: [p("rook", "d1", "white")], gave: [] }, piece: p("rook", "d1", "white"), already: false, line: line(42, 4, 2),
          motif: { kind: "fork", by: p("rook", "d6", "black"), targets: [p("rook", "d1", "white"), p("queen", "a5", "white")], check: false },
        },
        { kind: "missedMaterial", amount: 1, trade: { won: [p("pawn", "c5", "black")], gave: [] }, piece: p("pawn", "c5", "black"), line: line(41, 0), motif: { kind: "hanging", piece: p("pawn", "c5", "black"), by: p("queen", "a3", "white"), defended: false, moved: false } },
      ],
    },
    { ply: 52, facts: [{ kind: "missedMate", moves: 3, back_rank: false, line: line(52, 5) }] },
    { ply: 67, facts: [swing(-150, -210)] },
    {
      ply: 30,
      facts: [{
        kind: "onlyMove", line: { from_ply: 30, san: ["Nf6"], uci: ["e4f6"], key: 0, motif: null }, reason: null,
        best: { kind: "cp", value: -60 }, second: { kind: "cp", value: 120 },
      }],
    },
    { ply: 60, facts: [{ kind: "mates", moves: 4, back_rank: false, line: line(60, 5) }] },
  ];
}

/** Puzzles for design checks (positions and names made up). */
const MOCK_PUZZLES: PuzzleItem[] = [
  {
    id: 1,
    source: "game",
    fen: "rn1q1rk1/pp4bp/2ppb1p1/5p2/3P4/2P2N2/PP2QPPP/RNB1K2R w KQ - 2 10",
    solution: ["e2e6"],
    kind: "win",
    themes: ["hangingPiece", "oneMove"],
    phase: "opening",
    score: { kind: "cp", value: 730 },
    reason: {
      kind: "winsMaterial",
      // The engine's line wins more later: the screen names only what the solution takes.
      amount: 9,
      trade: null,
      piece: { piece: "bishop", square: "e6", color: "black" },
      motif: { kind: "hanging", piece: { piece: "bishop", square: "e6", color: "black" }, by: { piece: "queen", square: "e2", color: "white" }, defended: false, moved: false },
      back: false,
      line: { from_ply: 19, san: ["Qxe6+", "Kh8", "Qe2"], uci: ["e2e6", "g8h8", "e6e2"], key: 0, motif: null },
    },
    last_move: "c8e6",
    game: { id: 1, opponent: "Kasparek", vs_computer: false, played_at: Date.now() - 86_400_000, date_precision: "time", ply: 19, played: "O-O" },
    attempts: 0,
    solved: 0,
    last_result: null,
    step: 0,
    due_at: null,
    retired: false,
    rating: null,
    source_url: null,
    external_id: null,
  },
  {
    id: 2,
    source: "game",
    fen: "r3qrk1/pp3ppp/2pp4/2b1p3/P2nP3/1PNP1N2/2P2PP1/R2Q1RK1 b - - 0 11",
    solution: ["d4f3", "d1f3", "c5d4", "c3e2", "d4a1"],
    kind: "win",
    themes: ["deflection", "long"],
    phase: "middlegame",
    score: { kind: "cp", value: 490 },
    reason: null,
    last_move: "a2a4",
    game: { id: 2, opponent: "Stockfish level 1", vs_computer: true, played_at: Date.now() - 3 * 86_400_000, date_precision: "time", ply: 22, played: "Bb6" },
    attempts: 1,
    solved: 0,
    last_result: "failed",
    step: 1,
    due_at: Date.now() - 3_600_000,
    retired: false,
    rating: null,
    source_url: null,
    external_id: null,
  },
  {
    id: 3,
    source: "game",
    fen: "r3r1k1/p4p1p/1pn2BpQ/2qp4/4p3/8/PPP2PPP/3R1RK1 b - - 2 20",
    solution: ["c5f8"],
    kind: "hold",
    themes: ["oneMove"],
    phase: "middlegame",
    score: { kind: "cp", value: -120 },
    reason: null,
    last_move: "g5f6",
    game: { id: 3, opponent: "Marlowe", vs_computer: false, played_at: Date.now() - 5 * 86_400_000, date_precision: "time", ply: 40, played: "Ne5" },
    attempts: 0,
    solved: 0,
    last_result: null,
    step: 0,
    due_at: null,
    retired: false,
    rating: null,
    source_url: null,
    external_id: null,
  },
];

/** A Lichess puzzle (the example row on database.lichess.org, CC0). */
const MOCK_LICHESS: PuzzleItem = {
  id: 100,
  source: "lichess",
  fen: "q5nr/1ppknQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 w - - 1 18",
  solution: ["a2e6", "d7d8", "f7f8"],
  kind: "win",
  themes: ["mate", "mateIn2", "middlegame", "short"],
  phase: "middlegame",
  score: null,
  reason: null,
  last_move: "e8d7",
  game: null,
  attempts: 0,
  solved: 0,
  last_result: null,
  step: 0,
  due_at: null,
  retired: false,
  rating: 1760,
  source_url: "https://lichess.org/yyznGmXs/black#34",
  external_id: "yyznG",
};


// Endgame drills: the built-in positions; replies are any legal move (no tables here).
const DRILLS: [string, DrillInfo["topic"], string, DrillInfo["goal"], boolean][] = [
  ["mate-q-1", "mates", "8/8/8/4k3/8/8/8/3QK3 w - - 0 1", "mate", false],
  ["mate-q-2", "mates", "8/8/2k5/8/8/5K2/8/7Q w - - 0 1", "mate", false],
  ["mate-r-1", "mates", "8/8/8/4k3/8/8/8/R3K3 w - - 0 1", "mate", false],
  ["mate-r-2", "mates", "8/8/8/8/3k4/8/8/4K2R w - - 0 1", "mate", false],
  ["mate-bb-1", "mates", "8/8/8/4k3/8/8/8/2B1KB2 w - - 0 1", "mate", false],
  ["mate-bn-1", "mates", "k7/8/8/8/8/8/8/4KBN1 w - - 0 1", "mate", false],
  ["mate-bn-2", "mates", "7k/8/8/8/8/8/8/4KBN1 w - - 0 1", "mate", false],
  ["pawn-win-1", "pawns", "8/8/8/4k3/8/8/3PK3/8 w - - 0 1", "win", false],
  ["pawn-win-2", "pawns", "8/8/8/2k5/8/1K6/2P5/8 w - - 0 1", "win", false],
  ["pawn-win-3", "pawns", "8/8/3k4/8/3K4/8/3P4/8 w - - 0 1", "win", false],
  ["pawn-draw-1", "pawns", "4k3/8/8/4K3/4P3/8/8/8 b - - 0 1", "draw", false],
  ["pawn-draw-2", "pawns", "8/8/3k4/8/8/3K4/3P4/8 b - - 0 1", "draw", false],
  ["pawn-square-1", "pawns", "8/K7/5k2/8/8/8/2P5/8 b - - 0 1", "draw", false],
  ["pawn-square-2", "pawns", "K7/8/8/5P2/1k6/8/8/8 b - - 0 1", "draw", false],
  ["mate-q-random", "mates", "8/8/8/4k3/8/8/8/3QK3 w - - 0 1", "mate", true],
  ["mate-r-random", "mates", "8/8/8/4k3/8/8/8/R3K3 w - - 0 1", "mate", true],
  ["mate-bb-random", "mates", "8/8/8/4k3/8/8/8/2B1KB2 w - - 0 1", "mate", true],
  ["mate-bn-random", "mates", "7k/8/8/8/8/8/8/4KBN1 w - - 0 1", "mate", true],
  ["pp-race", "pawns", "8/8/p7/8/1k2K3/8/7P/8 w - - 0 1", "win", false],
  ["pp-escort", "pawns", "8/1p6/3kP3/6K1/8/8/8/8 w - - 0 1", "win", false],
  ["pp-catch", "pawns", "8/8/4K3/p7/4P3/8/7k/8 w - - 0 1", "win", false],
  ["pp-race-draw", "pawns", "4K2k/8/8/7p/8/8/3P4/8 w - - 0 1", "draw", false],
  ["rp-cut-1", "rooks", "K7/2R5/6k1/7p/8/8/8/8 w - - 0 1", "win", false],
  ["rp-cut-2", "rooks", "6K1/8/3k4/2p5/8/8/7R/8 w - - 0 1", "win", false],
  ["rp-king-1", "rooks", "8/8/5RK1/2k5/2p5/8/8/8 w - - 0 1", "win", false],
  ["rp-king-2", "rooks", "8/2K5/8/7p/7k/4R3/8/8 w - - 0 1", "win", false],
  ["rp-behind", "rooks", "8/8/8/8/6kp/7R/3K4/8 w - - 0 1", "win", false],
  ["rp-check", "rooks", "8/8/7R/8/5p2/4k3/K7/8 w - - 0 1", "win", false],
  ["rp-hold-1", "rooks", "2R1K3/8/8/8/8/8/3p4/4k3 w - - 0 1", "draw", false],
  ["rp-hold-2", "rooks", "8/8/8/8/1R6/3k4/3p4/7K w - - 0 1", "draw", false],
  ["rp-pawn-1", "rooks", "8/8/2K5/3P3k/8/8/8/7r w - - 0 1", "draw", false],
  ["rp-pawn-2", "rooks", "8/4kr2/1P6/2K5/8/8/8/8 w - - 0 1", "draw", false],
  ["rp-pawn-3", "rooks", "5k2/8/4r3/P7/K7/8/8/8 w - - 0 1", "draw", false],
  ["lucena-1", "rooks", "3K4/3P1k2/8/8/8/8/r7/4R3 w - - 0 1", "win", false],
  ["lucena-2", "rooks", "1K6/1P1k4/8/8/8/8/r7/2R5 w - - 0 1", "win", false],
  ["philidor-1", "rooks", "4k3/R7/1r6/3KP3/8/8/8/8 b - - 0 1", "draw", false],
  ["philidor-2", "rooks", "4k3/R7/4P3/3K4/8/8/8/1r6 b - - 0 1", "draw", false],
  ["saavedra", "rooks", "8/2P5/8/8/3r4/8/2K5/k7 w - - 0 1", "win", false],
  ["qp-centre", "queens", "K7/8/8/8/8/8/2kp4/7Q w - - 0 1", "win", false],
  ["qp-knight", "queens", "K7/8/8/8/8/8/1pk5/7Q w - - 0 1", "win", false],
  ["qp-bishop", "queens", "6K1/8/8/8/8/3Q4/2p5/1k6 b - - 0 1", "draw", false],
  ["qp-rook", "queens", "6K1/8/8/8/8/1Q6/p7/1k6 b - - 0 1", "draw", false],
  ["q-rook", "queens", "8/8/8/3k4/8/3r4/8/Q3K3 w - - 0 1", "win", false],
];

function mockDrills(): DrillInfo[] {
  const day = 86_400_000;
  const builtIn: DrillInfo[] = DRILLS.map(([id, topic, fen, goal, random], i) => ({
    id,
    topic,
    goal,
    fen,
    user: fen.includes(" b ") ? "black" : "white",
    ready: true,
    random,
    game: null,
    progress:
      i === 0
        ? { attempts: 2, solved: 2, last_result: "solved", step: 2, due_at: Date.now() + 3 * day, best_moves: 9 }
        : i === 2
          ? { attempts: 1, solved: 1, last_result: "mistake", step: 1, due_at: Date.now() - day, best_moves: 19 }
          : i === 4
            ? { attempts: 1, solved: 0, last_result: "failed", step: 1, due_at: Date.now() - day, best_moves: null }
            : { attempts: 0, solved: 0, last_result: null, step: 0, due_at: null, best_moves: null },
  }));
  return builtIn.concat(ownDrills());
}

/** Positions from your games (?own=none for none). */
const OWN: [string, string, "win" | "draw", string, number, string, boolean, "draw" | "loss" | null][] = [
  ["game:1", "8/1R6/3K4/8/7k/6p1/8/8 w - - 2 56", "win", "Kastanie", 111, "Re7", false, "draw"],
  ["game:2", "8/8/4R3/8/8/3p4/2k5/6K1 w - - 1 48", "win", "Kastanie", 95, "Rd6", false, "draw"],
  ["game:3", "8/8/4k3/8/3K4/8/4P3/8 b - - 0 48", "draw", "Level 6", 96, "Kd6", true, "loss"],
];

function ownDrills(): DrillInfo[] {
  if (new URLSearchParams(location.search).get("own") === "none") return [];
  const free = { attempts: 0, solved: 0, last_result: null, step: 0, due_at: null, best_moves: null };
  return OWN.map(([id, fen, goal, opponent, ply, played, vs_computer, after], i) => ({
    id,
    topic: "yours",
    goal,
    fen,
    user: fen.includes(" b ") ? "black" : "white",
    ready: true,
    random: false,
    game: { id: 100 + i, opponent, vs_computer, played_at: Date.now() - (i + 2) * 86_400_000, date_precision: "time", ply, played, after },
    progress: i === 0 ? { attempts: 1, solved: 0, last_result: "failed", step: 1, due_at: Date.now() - 1000, best_moves: null } : free,
  }));
}

function mockScan(): EndgameScanStatus {
  // ?scan=running / failed / done (default).
  const v = new URLSearchParams(location.search).get("scan") ?? "done";
  return {
    phase: v === "running" ? "scanning" : v === "failed" ? "failed" : "idle",
    games_done: 64,
    games_total: 178,
    added: 0,
    uncovered: { small: 26, large: 121 },
    requests: 0,
    error: v === "failed" ? "the Lichess tablebase did not answer: timed out" : null,
    finished_at: Date.now(),
  };
}

function mockTables(): EndgameTablesStatus {
  // ?eg=none / downloading / ready (default).
  const v = new URLSearchParams(location.search).get("eg") ?? "ready";
  const pack = { files: 64, present: v === "ready" ? 64 : v === "downloading" ? 21 : 0, bytes: 49_798_720, missing_bytes: v === "ready" ? 0 : 31_000_000 };
  return {
    phase: v === "downloading" ? "downloading" : "idle",
    set: v === "downloading" ? "pack" : null,
    files_done: 21,
    files_total: 64,
    bytes_done: 18_600_000,
    bytes_total: 49_798_720,
    pack,
    full: { files: 290, present: pack.present, bytes: 983_957_920, missing_bytes: 983_957_920 - (pack.bytes - pack.missing_bytes) },
    folder: null,
    folder_files: 0,
    error: null,
  };
}

function mockMove(fen: string, from: string, to: string, promotion: string | null, userMoves: number): EndgameMoveReply | null {
  const pos = Chess.fromSetup(parseFen(fen).unwrap()).unwrap();
  const move = parseUci(`${from}${to}${promotion ?? ""}`);
  const legalMove = move && pos.isLegal(move) ? move : parseUci(`${from}${to}q`);
  if (!legalMove || !pos.isLegal(legalMove)) return null;
  const played = { uci: makeUci(legalMove), san: makeSan(pos, legalMove) };
  pos.play(legalMove);
  // ?egmistake: the first move is a mistake.
  if (userMoves === 1 && new URLSearchParams(location.search).has("egmistake")) {
    return { played, mistake: { before: "win", after: "draw", better: "d1d4" }, reply: null, reached: null, fen: makeFen(pos.toSetup()) };
  }
  if (pos.isCheckmate()) return { played, mistake: null, reply: null, reached: "mate", fen: makeFen(pos.toSetup()) };
  const replies = [...pos.allDests()].flatMap(([sq, dests]) => [...dests].map((d) => ({ from: sq, to: d })));
  const r = replies[Math.floor(Math.random() * replies.length)];
  if (!r) return { played, mistake: null, reply: null, reached: "dead_draw", fen: makeFen(pos.toSetup()) };
  const reply = { uci: makeUci(r), san: makeSan(pos, r) };
  pos.play(r);
  return { played, mistake: null, reply, reached: null, fen: makeFen(pos.toSetup()) };
}

export function mockCall(command: string, args?: Record<string, unknown>): unknown {
  switch (command) {
    case "game_review":
      // ?review=3: waiting; ?review=4: outdated (settings changed).
      if (args?.id === 3) return { analysis_id: 2, status: "queued", review: null, lines: [] };
      if (args?.id === 4) return { analysis_id: 3, status: "outdated", review: null, lines: [] };
      return mockReview();
    case "explain_moves":
      return args?.id === 3 || args?.id === 4 ? [] : mockExplanations();
    case "move_ideas":
      // What each move does comes from the core; the mock's moves get none.
      return [];
    case "coach_past":
      return { said: {}, last: {} };
    case "coach_remember":
      return null;
    case "analysis_status":
      // ?noengine: no engine found (the first start without Stockfish).
      if (flag("noengine")) return { state: "no-engine", game_id: null, done: 0, total: 0, queued: 0, held: false, error: null, remaining_s: null } satisfies AnalysisStatus;
      // ?held: the user paused the background work.
      return { state: "running", game_id: 1, done: 34, total: 81, queued: 3, held: new URLSearchParams(location.search).has("held"), error: null, remaining_s: 3140 } satisfies AnalysisStatus;
    case "settings_get":
      return {
        // ?welcome: the first start.
        onboarded: !flag("welcome"),
        // Dev screenshots: ?theme=light / ?theme=dark and ?font=18.
        ui: { theme: (new URLSearchParams(location.search).get("theme") ?? "system") as Theme, start: "play-chesscom", font_size: Number(new URLSearchParams(location.search).get("font") ?? 15), keyboard_hints: true },
        // ?noaccounts: nothing linked yet.
        accounts: flag("noaccounts") ? { chesscom: null, lichess: null } : { chesscom: "Luftmensch", lichess: "luftmensch" },
        engine: { path: null, threads: 7, hash_mb: 256 },
        import: { sync_on_start: true, my_names: ["L. Mensch"] },
        analysis: { auto: "new", processes: 6, depth: "standard", limits: { excellent: 0.02, good: 0.05, inaccuracy: 0.1, mistake: 0.2 }, puzzle_nodes: 8_000_000 },
        sound: { enabled: true, volume: 70 },
        puzzles: { repeat_own: true },
        endgames: { folder: null, lichess_api: false },
        // ?band=none: the explorer asks for the band; ?band=1000-1400 etc.; ?speed=blitz.
        openings: {
          play_on: true,
          explorer_band: new URLSearchParams(location.search).get("band") === "none" ? null : ((new URLSearchParams(location.search).get("band") ?? "1400-1800") as ExplorerBand),
          explorer_speed: new URLSearchParams(location.search).get("speed") === "blitz" ? "blitz" : "rapid",
        },
        // ?voice=burl or ?voice=mila: the review in a coach's voice.
        // ?best=now: the best move shown at once.
        review: {
          voice: (["burl", "mila"] as const).find((v) => v === new URLSearchParams(location.search).get("voice")) ?? "standard",
          best_move: new URLSearchParams(location.search).get("best") === "now" ? "now" : "click",
        },
        updates: { check: flag("update") ? true : null, dismissed: null },
      } satisfies Settings;
    case "games_list": {
      const limit = Number(args?.limit ?? 100);
      return { rows: ALL.slice(0, limit), next: null } satisfies GamePage;
    }
    case "games_options":
      return { sources: ["chesscom", "lichess", "pgn"], time_classes: ["bullet", "blitz", "rapid"], computers: true };
    case "games_rating_lines": {
      const f = (args?.filter ?? {}) as { sources?: string[]; time_classes?: string[] };
      const lines: RatingLine[] = [];
      let seen = 0;
      for (const r of ALL) {
        const own = r.user_color === "white" ? r.white.rating_after : r.user_color === "black" ? r.black.rating_after : null;
        if (r.rated !== true || r.source === "pgn" || !r.time_class || own === null) continue;
        if (f.sources?.length && !f.sources.includes(r.source)) continue;
        if (f.time_classes?.length && !f.time_classes.includes(r.time_class)) continue;
        let line = lines.find((l) => l.source === r.source && l.time_class === r.time_class);
        if (!line) lines.push((line = { source: r.source as RatingLine["source"], time_class: r.time_class as RatingLine["time_class"], games: 0, recent: 0, points: [] }));
        line.games++;
        if (seen++ < 60) line.recent++;
        if (line.points.length < 20) line.points.push([r.played_at, own, r.outcome as RatingLine["points"][number][2]]);
      }
      for (const l of lines) l.points.reverse();
      return lines.sort((a, b) => b.recent - a.recent || b.games - a.games);
    }
    case "games_summary":
      return { total: ALL.length, won: 24, drawn: 12, lost: 24 } satisfies Summary;
    case "game_detail": {
      const game = ALL.find((g) => g.id === args?.id) ?? ALL[0];
      return { game, pgn: MOVES.join(" "), initial_fen: null, started_at: game.played_at, ended_at: null, moves: MOVES.map((san, i) => ({ san, uci: UCIS[i], clock_ms: CLOCKS[i] })) } satisfies GameDetail;
    }
    case "lichess_db_status": {
      // ?ldb=none / downloading / importing / installed (default) / update.
      const v = new URLSearchParams(location.search).get("ldb") ?? "installed";
      const installed = { puzzles: 3_016_486, file_date: "Tue, 01 Dec 2026 20:55:29 GMT", imported_at: Date.now() - 86_400_000, bytes: 448_000_000 };
      return {
        phase: v === "downloading" ? "downloading" : v === "importing" ? "importing" : "idle",
        downloaded: 121_000_000,
        total: 311_006_374,
        import_read: 200_000_000,
        rows: 4_000_000,
        kept: 1_940_000,
        error: null,
        installed: v === "installed" || v === "update" ? installed : null,
        update: v === "update" ? { file_date: "Fri, 01 Jan 2027 20:55:29 GMT", size: 315_000_000 } : null,
        checked_at: Date.now() - 3 * 86_400_000,
        partial: 0,
      } satisfies LichessDbStatus;
    }
    case "puzzle_check":
      return { accepted: false, mate: false };
    case "puzzle_attempt":
      return null;
    case "puzzles_list":
      return args?.source === "lichess" ? [] : MOCK_PUZZLES;
    case "puzzle_rating":
      return { rating: 1612, deviation: 140, provisional: true, from_lichess: false, games: 4 } satisfies RatingView;
    case "lichess_themes":
      return ["advantage", "crushing", "fork", "kingsideAttack", "mate", "mateIn2", "middlegame", "pin", "short"];
    case "puzzle_weak_themes":
      return [
        { theme: "hangingPiece", allowed: 20, missed: 14 },
        { theme: "mate", allowed: 9, missed: 17 },
        { theme: "fork", allowed: 11, missed: 0 },
        { theme: "deflection", allowed: 2, missed: 3 },
      ];
    case "insights_report":
      return mockInsights();
    case "insights_analyze":
    case "insights_update":
      return 7;
    case "puzzle_next_lichess":
      return MOCK_LICHESS;
    case "puzzle_run_info": {
      const mode = args?.mode as RunMode;
      const day = 86_400_000;
      const recent: RunSummary[] = [23, 19, 26, 17, 21].map((score, i) => ({ id: 9 - i, mode, theme: null, started_at: Date.now() - (i + 1) * day, ended_at: Date.now() - (i + 1) * day + 180_000, score, mistakes: 3, puzzles: score + 3 }));
      return { seconds: mode === "clock3" ? 180 : mode === "clock5" ? 300 : null, lives: 3, best: 26, recent, ready: true } satisfies RunInfo;
    }
    case "puzzle_run_puzzles":
      // The same three positions over and over, ids made unique, rising ratings.
      return Array.from({ length: 8 }, (_, i) => {
        const n = Number(args?.from ?? 0) + i;
        const base = n % 2 === 0 ? MOCK_LICHESS : MOCK_PUZZLES[0];
        return { ...base, id: 0, source: "lichess", game: null, reason: null, rating: 600 + 60 * n, external_id: `mock${n}`, source_url: null } satisfies PuzzleItem;
      });
    case "puzzle_set_info": {
      const day = 86_400_000;
      const recent: RunSummary[] = [7, 5, 8, 6].map((score, i) => ({ id: 20 - i, mode: "theme", theme: String(args?.theme ?? "fork"), started_at: Date.now() - (i + 2) * day, ended_at: Date.now() - (i + 2) * day + 600_000, score, mistakes: 10 - score + 2, puzzles: 10 }));
      return { size: 10, best: 8, recent } satisfies SetInfo;
    }
    case "puzzle_set_finish":
      return { id: 21, best_before: 8, best: Math.max(8, Number((args?.run as RunRecord | undefined)?.score ?? 0)) } satisfies RunSaved;
    case "puzzle_run_finish":
      return { id: 10, best_before: 26, best: Math.max(26, Number((args?.run as RunRecord | undefined)?.score ?? 0)) } satisfies RunSaved;
    case "sync_status":
      return {
        running: location.hash.includes("syncing"),
        accounts: [
          { platform: "chesscom", account: "Luftmensch", phase: location.hash.includes("syncing") ? "running" : "idle", step: location.hash.includes("syncing") ? { done: 2, total: 14, label: "2026/09" } : null, received: 0, added: 412, skipped: 0, paused_seconds: null, error: null, last_finished_at: Date.now() - 4 * 60_000 },
          { platform: "lichess", account: "luftmensch", phase: "idle", step: null, received: 0, added: 0, skipped: 0, paused_seconds: null, error: null, last_finished_at: Date.now() - 4 * 60_000 },
        ],
      } satisfies SyncStatus;
    case "endgame_tables_status":
      return mockTables();
    case "endgame_drills":
      return mockDrills();
    case "endgame_scan":
      return null;
    case "endgame_scan_status":
      return mockScan();
    case "endgame_start": {
      const own = OWN.find(([id]) => id === args?.drill);
      if (own) return { fen: own[1], goal: own[2], user: own[1].includes(" b ") ? "black" : "white", optimum: own[2] === "draw" ? null : 9, limit: own[2] === "draw" ? null : 14, hold: 20 } satisfies DrillStart;
      const d = DRILLS.find(([id]) => id === args?.drill) ?? DRILLS[0];
      const optimum = d[3] === "draw" ? null : 7;
      return { fen: d[2], goal: d[3], user: d[2].includes(" b ") ? "black" : "white", optimum, limit: optimum === null ? null : 12, hold: 20 } satisfies DrillStart;
    }
    case "endgame_move":
      return mockMove(String(args?.fen), String(args?.from), String(args?.to), (args?.promotion as string | null) ?? null, Number(args?.userMoves ?? 1));
    case "endgame_hint": {
      const pos = Chess.fromSetup(parseFen(String(args?.fen)).unwrap()).unwrap();
      const [from, dests] = [...pos.allDests()].find(([, ds]) => ds.nonEmpty()) ?? [];
      return from === undefined || !dests ? null : makeUci({ from, to: [...dests][0] });
    }
    case "endgame_solution":
      return [];
    case "endgame_finish":
      return { attempts: 1, solved: 1, last_result: "solved", step: 1, due_at: Date.now() + 86_400_000, best_moves: 9 };
    case "library_cards":
      return mockCards();
    case "library_search":
      return mockSearch(String(args?.query ?? ""), (args?.side as Side) ?? "white");
    case "library_opening":
      return mockOpening(String(args?.id));
    case "explorer_status": {
      // ?ex=none / downloading / installed (default) / newer.
      const v = new URLSearchParams(location.search).get("ex") ?? "installed";
      const installed = { month: MOCK_EXPLORER_MONTH, games: 2_667_103, bytes: 16_242_864, note: "sample of 9.5 million games", newer: v === "newer", damaged: null };
      return {
        phase: v === "downloading" ? "downloading" : "idle",
        downloaded: 2_100_000,
        total: 5_000_000,
        error: null,
        installed: v === "none" || v === "downloading" ? null : installed,
        remote: null,
        checked_at: null,
        partial: 0,
      } satisfies ExplorerStatus;
    }
    case "explorer_lookup": {
      // ?ex=none: not downloaded; ?ex=newer: a file for a newer Luft.
      const v = new URLSearchParams(location.search).get("ex");
      if (v === "none" || v === "downloading") return { state: "missing" } satisfies ExplorerAnswer;
      if (v === "newer") return { state: "newer" } satisfies ExplorerAnswer;
      const key = String(args?.fen).split(" ").slice(0, 4).join(" ");
      const slices = MOCK_EXPLORER[key];
      const bands: ExplorerBand[] = ["under-1000", "1000-1400", "1400-1800", "1800-2200", "2200-up"];
      const base = args?.speed === "blitz" ? 0 : 6;
      const own = slices?.[base + bands.indexOf(args?.band as ExplorerBand)];
      const all = slices?.[base + 5];
      const hit = own ?? all;
      if (!hit) return { state: "few", month: MOCK_EXPLORER_MONTH } satisfies ExplorerAnswer;
      return {
        state: "moves",
        month: MOCK_EXPLORER_MONTH,
        total: hit.total,
        fallback: !own,
        moves: hit.moves.map(([uci, san, white, draws, black]) => ({ uci, san, white, draws, black })),
        note: null,
      } satisfies ExplorerAnswer;
    }
    case "opening_lesson":
      return MOCK_LESSONS[String(args?.id)] ?? null;
    case "learned_lines":
      return mockLearned();
    case "learn_line":
      return mockLearn(args?.line as NewLine);
    case "unlearn_line":
      return mockUnlearn(Number(args?.id));
    case "learned_finish":
      return mockFinish(args?.attempt as LearnedAttempt);
    case "opening_play_on":
      return mockPlayOn(args?.moves as string[], (args?.uci as string | null) ?? null, Boolean(args?.reply));
    case "engine_probe":
      if (flag("noengine")) throw { kind: "not-found" };
      return { name: "Stockfish 19", path: "/usr/bin/stockfish", author: null, max_threads: 1024, max_hash_mb: 33554432 };
    case "update_check":
      // ?windows&update: a newer release is out.
      return flag("windows") && flag("update") ? { version: "0.2.0", url: "https://github.com/MrGilfy/luft/releases/tag/v0.2.0" } : null;
    case "update_open":
      return null;
    case "app_info":
      // ?flatpak or ?windows: how Luft is installed (where Stockfish comes from).
      return {
        version: "0.1.0",
        config_dir: flag("windows") ? "C:\\Users\\Example\\AppData\\Roaming\\io.github.mrgilfy.luft" : "~/.config/luft",
        data_dir: flag("windows") ? "C:\\Users\\Example\\AppData\\Local\\io.github.mrgilfy.luft" : "~/.local/share/luft",
        install: flag("windows") ? "windows" : flag("flatpak") ? "flatpak" : "linux",
        cores: 12,
      };
    default:
      return null;
  }
}

function flag(name: string): boolean {
  return new URLSearchParams(location.search).has(name);
}
