// Sample Insights report for design checks in a plain browser (`?mock`). Synthetic games with
// fictional names; the numbers follow the shape of the Rust report, not its exact rules.

import type { AccuracyPoint, Average, Bucket, Findings, InsightGroup, InsightsPayload, InsightsReport, Issue, LastGame, Mean, MiniBoard, MotifsTab, MoveRef, OpeningRow, Outcome, Side, Tally, TimeTab } from "./ipc";

const DAY = 86_400_000;
const OPENINGS = [
  ["Italian Game: Giuoco Piano", "white", 34],
  ["Italian Game: Two Knights Defense", "white", 21],
  ["Italian Game", "white", 9],
  ["Queen's Pawn Game: London System", "white", 14],
  ["Scotch Game", "white", 6],
  ["Bishop's Opening", "white", 3],
  ["Vienna Game", "white", 2],
  ["Sicilian Defense: Najdorf Variation", "black", 26],
  ["Sicilian Defense: Alapin Variation", "black", 18],
  ["Caro-Kann Defense: Advance Variation", "black", 15],
  ["Caro-Kann Defense", "black", 7],
  ["Queen's Gambit Declined", "black", 11],
  ["Pirc Defense", "black", 4],
  ["Dutch Defense", "black", 2],
] as const;
const ENDS = { win: ["resignation", "checkmate", "timeout"], loss: ["resignation", "timeout", "checkmate", "abandoned"], draw: ["agreement", "repetition", "stalemate"] };

interface Fake {
  id: number;
  played_at: number;
  color: Side;
  outcome: Outcome;
  opening: string;
  opponent: string;
  rating: number;
  diff: number;
  pool: "rapid" | "blitz";
  end: string;
  accuracy: number | null;
  opening_acc: number | null;
  middlegame_acc: number | null;
  endgame_acc: number | null;
}

function games(): Fake[] {
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;
  const list: Fake[] = [];
  let id = 1;
  for (const [name, color, n] of OPENINGS) for (let i = 0; i < n; i++) list.push({ id: id++, color, opening: name } as Fake);
  list.sort(() => rnd() - 0.5);
  const now = Date.now();
  let rating = 1490;
  list.forEach((g, i) => {
    g.played_at = now - (list.length - i) * 2.1 * DAY;
    g.diff = Math.round((rnd() - 0.5) * 520);
    const p = 0.52 - g.diff / 1200 + (g.color === "white" ? 0.04 : -0.03);
    const r = rnd();
    g.outcome = r < p ? "win" : r < p + 0.08 ? "draw" : "loss";
    g.pool = i % 9 === 4 ? "blitz" : "rapid";
    rating += g.outcome === "win" ? 7 : g.outcome === "loss" ? -6 : 0;
    g.rating = rating;
    g.opponent = `opponent_${(i * 37) % 101}`;
    g.end = ENDS[g.outcome][Math.floor(rnd() * ENDS[g.outcome].length)];
    g.accuracy = i % 5 === 3 ? null : 62 + rnd() * 24 + (i / list.length) * 4;
    g.opening_acc = g.accuracy === null ? null : Math.min(99, g.accuracy + 8 + rnd() * 6);
    g.middlegame_acc = g.accuracy === null ? null : g.accuracy - 2 + (rnd() - 0.5) * 14;
    g.endgame_acc = g.accuracy === null || i % 3 === 0 ? null : g.accuracy - 7 + (rnd() - 0.5) * 22;
  });
  return list;
}

function wilson(p: number, n: number): [number, number] {
  if (n === 0) return [0, 1];
  const z = 1.96;
  const d = 1 + (z * z) / n;
  const c = (p + (z * z) / (2 * n)) / d;
  const h = (z * Math.sqrt((p * (1 - p)) / n + (z * z) / (4 * n * n))) / d;
  return [Math.max(0, c - h), Math.min(1, c + h)];
}

function tally(list: Fake[]): Tally {
  const won = list.filter((g) => g.outcome === "win").length;
  const drawn = list.filter((g) => g.outcome === "draw").length;
  const lost = list.length - won - drawn;
  const score = list.length ? (won + drawn / 2) / list.length : 0;
  const [low, high] = wilson(score, list.length);
  return { won, drawn, lost, score, low, high };
}

const group = (key: string, list: Fake[]): InsightGroup => ({ key, tally: tally(list), ids: list.map((g) => g.id) });

function mean(values: number[]): Mean | null {
  if (!values.length) return null;
  const m = values.reduce((a, b) => a + b, 0) / values.length;
  const sd = Math.sqrt(values.reduce((a, b) => a + (b - m) ** 2, 0) / Math.max(1, values.length - 1));
  const e = (1.96 * sd) / Math.sqrt(values.length);
  return { mean: m, low: m - e, high: m + e, n: values.length };
}

function average(list: Fake[], pick: (g: Fake) => number | null): Average | null {
  const v = list.map(pick).filter((x): x is number => x !== null);
  return v.length ? { mean: v.reduce((a, b) => a + b, 0) / v.length, n: v.length } : null;
}

/** A bucket of `n` moves with `bad` of them mistakes (games and plies made up). */
function bucket(key: string, n: number, bad: number, ids: number[]): Bucket {
  const refs: MoveRef[] = Array.from({ length: bad }, (_, i) => ({ game: ids[(i * 7) % ids.length], ply: 15 + ((i * 11) % 50) }));
  const rate = n ? bad / n : 0;
  const [low, high] = wilson(rate, n);
  return { key, moves: n, bad: refs, rate, low, high };
}

function timeTab(all: Fake[]): TimeTab {
  const ids = all.filter((g) => g.accuracy !== null).map((g) => g.id);
  const rapid = all.filter((g) => g.pool === "rapid");
  const trouble = rapid.filter((_, i) => i % 7 === 2);
  const phase = (p: "opening" | "middlegame" | "endgame", q1: number, md: number, q3: number, left: number, games: number) =>
    ({ phase: p, moves: games * 12, q1_ms: q1, median_ms: md, q3_ms: q3, left_at_start_ms: left, games });
  return {
    timed: all.length,
    controls: [
      { base_s: 600, increment_s: 0, games: rapid.length - 12, analyzed: 96, phases: [phase("opening", 1700, 4600, 10100, 600_000, 96), phase("middlegame", 4300, 10400, 19400, 531_000, 84), phase("endgame", 2000, 5600, 11400, 376_000, 51)] },
      { base_s: 600, increment_s: 5, games: 12, analyzed: 9, phases: [phase("opening", 1800, 6700, 14700, 600_000, 9), phase("middlegame", 5700, 12300, 20400, 559_000, 8), phase("endgame", 1700, 5800, 11300, 413_000, 6)] },
      { base_s: 180, increment_s: 2, games: all.length - rapid.length, analyzed: 3, phases: [] },
    ],
    trouble: group("trouble", trouble),
    calm: group("calm", all.filter((g) => !trouble.includes(g))),
    lost_on_time: all.filter((g) => g.outcome === "loss" && g.end === "timeout").map((g) => g.id),
    lost_on_time_better: all.filter((g) => g.outcome === "loss" && g.end === "timeout").slice(0, 2).map((g) => g.id),
    lost_on_time_analyzed: 4,
    by_clock: [bucket("50+", 2140, 368, ids), bucket("25-50", 310, 61, ids), bucket("10-25", 96, 22, ids), bucket("0-10", 24, 7, ids)],
    by_move_time: [bucket("0-2", 402, 41, ids), bucket("2-5", 480, 55, ids), bucket("5-15", 960, 178, ids), bucket("15-60", 690, 162, ids), bucket("60+", 38, 9, ids)],
    analyzed_moves: 2570,
    decided_moves: 610,
  };
}

function row(name: string | null, key: string, list: Fake[], children: OpeningRow[] = []): OpeningRow {
  return { name, group: group(key, list), accuracy: average(list, (g) => g.accuracy), opening_accuracy: average(list, (g) => g.opening_acc), children };
}

function by<T extends string>(list: Fake[], key: (g: Fake) => T): [T, Fake[]][] {
  const map = new Map<T, Fake[]>();
  for (const g of list) map.set(key(g), [...(map.get(key(g)) ?? []), g]);
  return [...map.entries()].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0]));
}

function openings(list: Fake[], side: Side): OpeningRow[] {
  const rows: OpeningRow[] = [];
  const other: [string, Fake[]][] = [];
  for (const [family, games] of by(list.filter((g) => g.color === side), (g) => g.opening.split(":")[0])) {
    if (games.length < 5) {
      other.push([family, games]);
      continue;
    }
    const variations = by(games, (g) => g.opening.split(": ")[1] ?? "");
    rows.push(row(family, "family", games, variations.length > 1 ? variations.map(([v, l]) => row(v || null, "variation", l)) : []));
  }
  if (other.length) rows.push(row(null, "other", other.flatMap(([, l]) => l), other.map(([f, l]) => row(f, "family", l))));
  return rows;
}

/** Positions for the small boards (checked with chessops: every move and arrow is legal).
 *  Allowed: after the user's move, the opponent's reply as the arrow; missed: before it, the
 *  user's better move as the arrow. */
const POSITIONS: { theme: string; missed: boolean; color: Side; fen: string; last: string; arrow: string; ply: number }[] = [
  { theme: "hangingPiece", missed: false, color: "white", fen: "r1bqk2r/ppp2p2/2np1n1p/2b1p1N1/2B1P2B/2NP4/PPP2PPP/R2QK2R b KQkq - 0 8", last: "f3g5", arrow: "h6g5", ply: 15 },
  { theme: "hangingPiece", missed: false, color: "black", fen: "rn1qkb1r/1p3ppp/p2pb3/4p3/4n3/1NN1BP2/PPP3PP/R2QKB1R w KQkq - 0 9", last: "f6e4", arrow: "f3e4", ply: 16 },
  { theme: "fork", missed: false, color: "black", fen: "r1bqk2r/pppp1ppp/2n2n2/2b1p1N1/2B1P3/8/PPPP1PPP/RNBQK2R w KQkq - 6 5", last: "f8c5", arrow: "g5f7", ply: 8 },
  { theme: "fork", missed: false, color: "white", fen: "r1bqkb1r/ppp2ppp/2n5/3pp3/4N3/3B1N2/PPPP1PPP/R1BQK2R b KQkq - 1 6", last: "c4d3", arrow: "d5e4", ply: 11 },
  { theme: "mate", missed: false, color: "white", fen: "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2", last: "g2g4", arrow: "d8h4", ply: 3 },
  { theme: "hangingPiece", missed: true, color: "white", fen: "rnbqkb1r/pppppppp/8/8/4P1n1/2N5/PPPP1PPP/R1BQKBNR w KQkq - 3 3", last: "f6g4", arrow: "d1g4", ply: 5 },
  { theme: "mate", missed: true, color: "white", fen: "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4", last: "g8f6", arrow: "h5f7", ply: 7 },
  { theme: "fork", missed: true, color: "white", fen: "r1bqk2r/pppp1ppp/2n2n2/2b1p1N1/2B1P3/8/PPPP1PPP/RNBQK2R w KQkq - 6 5", last: "f8c5", arrow: "g5f7", ply: 9 },
];
const CLASSES = ["blunder", "mistake", "miss"] as const;

/** Boards of one motif and way, newest first, on the newest analyzed games. */
function boards(analyzed: Fake[], theme: string | null, missed: boolean, n: number): MiniBoard[] {
  const pool = POSITIONS.filter((p) => (theme === null || p.theme === theme) && p.missed === missed);
  const fallback = POSITIONS.filter((p) => !p.missed);
  const list = pool.length ? pool : fallback;
  return analyzed
    .slice(-n * 3)
    .reverse()
    .filter((_, i) => i % 3 === (theme?.length ?? 0) % 3)
    .slice(0, n)
    .map((g, i) => {
      const p = list[i % list.length];
      return {
        game: g.id,
        ply: p.ply,
        played_at: g.played_at,
        opponent: g.opponent,
        color: p.color,
        class: missed ? "miss" : CLASSES[i % 2],
        fen: p.fen,
        last: p.last,
        arrow: theme === null ? null : p.arrow,
        badge: !missed,
      };
    });
}

function motifsTab(analyzed: Fake[]): MotifsTab {
  const quarter = (t: number) => Math.floor(new Date(t).getUTCMonth() / 3) + new Date(t).getUTCFullYear() * 4;
  const keys = [...new Set(analyzed.map((g) => quarter(g.played_at)))];
  const periods = keys.map((k) => {
    const list = analyzed.filter((g) => quarter(g.played_at) === k);
    return { from: list[0].played_at, to: list[list.length - 1].played_at, games: list.length };
  });
  const refs = (n: number, salt: number): MoveRef[] =>
    Array.from({ length: n }, (_, i) => ({ game: analyzed[(i * 13 + salt) % analyzed.length].id, ply: 12 + ((i * 7 + salt) % 40) }));
  const rates = (base: number, slope: number, salt: number) => periods.map((_, i) => Math.max(0, base + slope * i + (((i + salt) * 37) % 10) / 10 - 0.5));
  const series = (theme: string, allowed: number, missed: number, a: [number, number], m: [number, number], salt: number) => ({
    theme,
    allowed: refs(allowed, salt),
    missed: refs(missed, salt + 5),
    allowed_rate: rates(a[0], a[1], salt),
    missed_rate: rates(m[0], m[1], salt + 3),
    allowed_boards: boards(analyzed, theme, false, 5),
    missed_boards: boards(analyzed, theme, true, 5),
  });
  return {
    analyzed: analyzed.length,
    by_quarter: true,
    periods,
    top: [
      series("hangingPiece", 41, 14, [5.2, -0.5], [1.6, 0], 1),
      series("fork", 22, 11, [2.4, 0.1], [1.2, -0.1], 2),
      series("mate", 15, 13, [1.5, 0], [1.5, -0.2], 3),
      series("discoveredCheck", 6, 3, [0.7, 0], [0.4, 0], 4),
      series("skewer", 2, 5, [0.3, 0], [0.6, 0], 5),
    ],
    rest: [
      { theme: "pin", allowed: refs(2, 6), missed: refs(5, 7) },
      { theme: "trappedPiece", allowed: refs(4, 8), missed: refs(2, 9) },
      { theme: "backRankMate", allowed: refs(2, 10), missed: refs(1, 11) },
    ],
  };
}

/** `?outdated=287`: games with an earlier version's rating only; `&asked`: all asked for. */
function mockOutdated() {
  const q = typeof location !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
  const games = Number(q.get("outdated") ?? 0);
  return { games, waiting: q.has("asked") ? games : 0, ms: games * 9000 };
}

export function mockInsights(): InsightsPayload {
  const all = games();
  const analyzed = all.filter((g) => g.accuracy !== null);
  const values = analyzed.map((g) => g.accuracy!);
  const running = values.map((_, i) => {
    const w = values.slice(Math.max(0, i - 9), i + 1);
    return w.reduce((a, b) => a + b, 0) / w.length;
  }).slice(4);
  const cut = Date.now() - 91 * DAY;
  const pools = (["rapid", "blitz"] as const).map((pool) => {
    const list = all.filter((g) => g.pool === pool);
    // Rapid starts with a provisional rating that jumps around far below the rest.
    const early = [1200, 1080, 990, 1110, 1040, 1150, 1230, 1320];
    const points = list.map((g, i) => [g.played_at, pool === "rapid" && i < early.length ? early[i] : g.rating] as [number, number]);
    return { source: "chesscom" as const, time_class: pool, ids: list.map((g) => g.id), points, provisional: pool === "rapid" ? early.length : 0 };
  });
  pools.push({ source: "lichess", time_class: "blitz", ids: [9001, 9002], points: [[Date.now() - 40 * DAY, 1702], [Date.now() - 39 * DAY, 1695]], provisional: 0 } as never);
  const strengthOf = (d: number) => (d < -200 ? "much-weaker" : d < -100 ? "weaker" : d <= 100 ? "similar" : d <= 200 ? "stronger" : "much-stronger");
  const last: LastGame[] = all.slice(-20).map((g) => ({ id: g.id, played_at: g.played_at, outcome: g.outcome, color: g.color, opponent: g.opponent, opening: g.opening, accuracy: g.accuracy }));
  const report: InsightsReport = {
    games: all.length,
    analyzed: analyzed.length,
    overview: {
      score: group("all", all),
      accuracy: {
        mean: mean(values)!,
        running,
        recent: mean(analyzed.filter((g) => g.played_at >= cut).map((g) => g.accuracy!)),
        before: mean(analyzed.filter((g) => g.played_at < cut).map((g) => g.accuracy!)),
        ids: analyzed.map((g) => g.id),
      },
      pools,
      last,
      issues: [],
      latest: boards(analyzed, null, false, 5),
      mistakes: Array.from({ length: 87 }, (_, i) => ({ game: analyzed[analyzed.length - 1 - (i % analyzed.length)].id, ply: 10 + ((i * 7) % 50) })),
    },
    results: {
      colors: (["white", "black"] as const).map((s) => group(s, all.filter((g) => g.color === s))),
      time_classes: [
        { group: group("blitz", all.filter((g) => g.pool === "blitz")), controls: [[180, 2]] },
        { group: group("rapid", all.filter((g) => g.pool === "rapid")), controls: [[600, 0], [600, 5]] },
      ],
      strength: ["much-weaker", "weaker", "similar", "stronger", "much-stronger"].map((k) => group(k, all.filter((g) => strengthOf(g.diff) === k))),
      won_by: by(all.filter((g) => g.outcome === "win"), (g) => g.end).map(([k, l]) => group(k, l)),
      lost_by: by(all.filter((g) => g.outcome === "loss"), (g) => g.end).map(([k, l]) => group(k, l)),
      drawn_by: by(all.filter((g) => g.outcome === "draw"), (g) => g.end).map(([k, l]) => group(k, l)),
    },
    openings: { white: openings(all, "white"), black: openings(all, "black") },
    accuracy: {
      games: analyzed.map((g): AccuracyPoint => ({ id: g.id, played_at: g.played_at, opponent: g.opponent, game: g.accuracy, opening: g.opening_acc, middlegame: g.middlegame_acc, endgame: g.endgame_acc })),
      phases: (["opening", "middlegame", "endgame"] as const).map((phase) => {
        const list = analyzed.filter((g) => g[`${phase}_acc`] !== null);
        const values = list.map((g) => g[`${phase}_acc`]!);
        return { phase, mean: mean(values), values, ids: list.map((g) => g.id) };
      }),
      open_moves: 2570,
      decided_moves: 610,
    },
    time: timeTab(all),
    motifs: motifsTab(analyzed),
    findings: { accuracy: null, results: null, openings: null, time: null, motifs: null },
  };
  // Findings and issues from the numbers above (the Rust side decides them; here only the shape).
  const [, mg, eg] = report.accuracy.phases;
  const clockLow = report.time.by_clock.find((b) => b.key === "0-10")!;
  const clockHigh = report.time.by_clock.find((b) => b.key === "50+")!;
  const share = (b: Bucket) => ({ k: b.bad.length, n: b.moves, rate: b.rate, low: b.low, high: b.high });
  const top = report.motifs.top[0];
  const findings: Findings = {
    accuracy: mg.mean && eg.mean ? { kind: "phase", low: "endgame", high: "middlegame", low_mean: eg.mean, high_mean: mg.mean, ids: eg.ids } : null,
    results: null,
    openings: null,
    time: { kind: "clock", low: share(clockLow), high: share(clockHigh), line_ms: null, moves: clockLow.bad },
    motifs: { theme: top.theme, early: 5.4, late: 3.9, early_games: 48, late_games: 49, clear: false },
  };
  const total = report.motifs.top.reduce((a, s) => a + s.allowed.length + s.missed.length, 0);
  const issues: Issue[] = [
    {
      area: "motifs",
      z: 3.5,
      finding: {
        kind: "motif",
        theme: top.theme,
        missed: false,
        share: { k: top.allowed.length, n: total, rate: top.allowed.length / total, low: 0, high: 0 },
        games: 33,
        analyzed: analyzed.length,
        next_theme: "fork",
        next_missed: false,
        next: { k: 22, n: total, rate: 22 / total, low: 0, high: 0 },
        moves: top.allowed,
      },
    },
    ...(findings.accuracy ? [{ area: "accuracy" as const, z: 2.9, finding: findings.accuracy }] : []),
    { area: "time", z: 2.2, finding: findings.time! },
  ];
  report.findings = findings;
  // `?issues=0` … `?issues=3`: fewer issues, for the "only n are clear" line.
  const wanted = typeof location !== "undefined" ? new URLSearchParams(location.search).get("issues") : null;
  report.overview.issues = issues.slice(0, wanted === null ? 3 : Number(wanted));
  return { report, options: { sources: ["chesscom", "lichess"], time_classes: ["blitz", "rapid"], computers: true }, outdated: mockOutdated(), rest_plies: 2100, rest_waiting: false, ms_per_ply: 520 };
}
