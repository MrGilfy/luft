// Sample answers of the Openings commands for design checks in a plain browser (`?mock`; with
// `&learned=none` the Train list is empty). The library's 48 openings, texts and main lines are
// the bundled library.json; variations are a hand-made sample for the Italian Game only (the app
// takes them from the Lichess chess-openings data). Only loaded in development builds.

import { Chess } from "chessops/chess";
import { makeFen } from "chessops/fen";
import { makeSan, parseSan } from "chessops/san";
import { makeUci, parseUci } from "chessops/util";
import raw from "../../../crates/core/data/openings/library.json?raw";
import type { LearnedAttempt, LearnedLine, LibrarySearch, NewLine, Opening, OpeningCard, OpeningGroup, OpeningLine, PlayOnStep, Side } from "./ipc";

interface Entry {
  id: string;
  name: string;
  side: Side;
  root: string;
  main: string;
  text: string;
}

const ENTRIES: Entry[] = JSON.parse(raw).openings;

function play(pgn: string): { san: string[]; uci: string[]; fen: string } {
  const pos = Chess.default();
  const out = { san: [] as string[], uci: [] as string[], fen: "" };
  for (const token of pgn.split(/\s+/).filter((x) => x && !x.endsWith("."))) {
    const move = parseSan(pos, token);
    if (!move) break;
    out.san.push(makeSan(pos, move));
    out.uci.push(makeUci(move));
    pos.play(move);
  }
  out.fen = makeFen(pos.toSetup());
  return out;
}

function group(first: string): OpeningGroup {
  return first === "e4" ? "e4" : first === "d4" ? "d4" : first === "c4" || first === "Nf3" ? "flank" : "other";
}

function card(e: Entry): OpeningCard {
  const root = play(e.root);
  return { id: e.id, name: e.name, side: e.side, group: group(root.san[0]), in_library: true, fen: root.fen, last: root.uci.at(-1) ?? null };
}

/** A sample answer: taking back on the last move's square if that is legal, else the first legal
 *  move (the app's answers are Stockfish's). */
function answerAfter(uci: string[]): OpeningLine["answer"] {
  const pos = Chess.default();
  for (const u of uci) pos.play(parseUci(u)!);
  const all = [...pos.allDests()].flatMap(([from, d]) => [...d].map((to) => ({ from, to })));
  const last = uci.length ? parseUci(uci.at(-1)!) : undefined;
  const move = all.find((m) => last && "to" in last && m.to === last.to) ?? all[0];
  return move ? { uci: makeUci(move), san: makeSan(pos, move) } : null;
}

/** A line; its side is who plays the last move (the app's rule, without the open cases). */
function line(name: string, pgn: string, side?: Side): OpeningLine {
  const p = play(pgn);
  return { name, eco: "C50", san: p.san, uci: p.uci, side: side ?? (p.san.length % 2 === 1 ? "white" : "black"), side_open: false, answer: answerAfter(p.uci) };
}

const ITALIAN_VARIATIONS: Opening["variations"] = [
  {
    short: "Two Knights Defense",
    lines: [
      line("Italian Game: Two Knights Defense", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6"),
      line("Italian Game: Two Knights Defense, Modern Bishop's Opening", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. d3"),
      line("Italian Game: Two Knights Defense, Fried Liver Attack", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Ng5 d5 5. exd5 Nxd5 6. Nxf7"),
      line("Italian Game: Two Knights Defense, Traxler Counterattack", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Ng5 Bc5"),
    ],
  },
  {
    short: "Giuoco Pianissimo",
    lines: [
      line("Italian Game: Giuoco Pianissimo", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. d3"),
      line("Italian Game: Giuoco Pianissimo, Normal", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. d3 Nf6 5. c3"),
    ],
  },
  { short: "Evans Gambit", lines: [line("Italian Game: Evans Gambit", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. b4")] },
  { short: "Hungarian Defense", lines: [line("Italian Game: Hungarian Defense", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Be7")] },
];

const GROB: Opening = { id: "f:Grob Opening", name: "Grob Opening", side: "white", in_library: false, text: null, main: line("Grob Opening", "1. g4"), variations: [] };

export function mockOpening(id: string): Opening | null {
  if (id === GROB.id) return GROB;
  const e = ENTRIES.find((x) => x.id === id);
  if (!e) return null;
  const main = play(e.main);
  return {
    id: e.id,
    name: e.name,
    side: e.side,
    in_library: true,
    text: e.text,
    main: { name: e.name, eco: "C50", san: main.san, uci: main.uci, side: e.side, side_open: false, answer: answerAfter(main.uci) },
    variations: id === "italian" ? ITALIAN_VARIATIONS : [],
  };
}

export const mockCards = (): OpeningCard[] => ENTRIES.map(card);

export function mockSearch(query: string, side: Side): LibrarySearch {
  const q = query.trim().toLowerCase();
  const rank = (c: OpeningCard) => (c.side !== side ? 2 : 0) + (c.in_library ? 0 : 1);
  const all = [...mockCards(), { ...card({ ...ENTRIES[0], id: GROB.id, name: GROB.name, root: "1. g4" }), in_library: false }];
  const openings = all.filter((c) => c.name.toLowerCase().includes(q)).sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
  const italian = card(ENTRIES[0]);
  const variations = ITALIAN_VARIATIONS.flatMap((v) => v.lines)
    .filter((l) => l.name.toLowerCase().replace("italian game: ", "").includes(q))
    .map((l) => {
      const p = play(l.san.join(" "));
      return { card: { ...italian, side: l.side, fen: p.fen, last: p.uci.at(-1) ?? null }, short: l.name.replace("Italian Game: ", ""), line: l };
    });
  return { openings, variations, more: 0 };
}

// ---------- Learned lines: a sample list, kept in memory ----------

const DAY = 86_400_000;
let nextId = 1;
let learned: LearnedLine[] | null = null;

function make(line: NewLine, due: number, main = true): LearnedLine {
  const name = ENTRIES.find((e) => e.id === line.opening)?.name ?? line.name;
  return { ...line, id: nextId++, added_at: Date.now() - 10 * DAY, attempts: due > 0 ? 2 : 0, last_result: due > 0 ? "solved" : null, step: due > 0 ? 2 : 0, due_at: Date.now() + due, last_at: due > 0 ? Date.now() - DAY : null, opening_name: name, main };
}

function sample(): LearnedLine[] {
  const mode = new URLSearchParams(location.search).get("learned");
  if (mode === "none") return [];
  // `learned=later`: nothing due now, the first two later today.
  const soon = (late: number) => {
    const end = new Date();
    end.setHours(23, 30, 0, 0);
    return Math.max(60_000, Math.min(late, end.getTime() - Date.now()));
  };
  const of = (id: string, due: number) => {
    const o = mockOpening(id)!;
    return make({ side: o.side, moves: o.main.uci, name: o.main.name, eco: o.main.eco, opening: id }, due);
  };
  const fried = ITALIAN_VARIATIONS[0].lines[2];
  return [
    of("italian", mode === "later" ? soon(2 * 3_600_000) : -DAY),
    of("caro-kann", mode === "later" ? soon(5 * 3_600_000) : -2 * 3_600_000),
    of("sicilian", DAY),
    of("london", 3 * DAY),
    make({ side: "white", moves: fried.uci, name: fried.name, eco: fried.eco, opening: "italian" }, 5 * DAY, false),
    of("scotch", 9 * DAY),
    of("scandinavian", 38 * DAY),
  ];
}

export function mockLearned(): LearnedLine[] {
  learned ??= sample();
  return learned;
}

export function mockLearn(line: NewLine): LearnedLine {
  const list = mockLearned();
  const same = list.find((l) => l.side === line.side && l.moves.join(" ") === line.moves.join(" "));
  if (same) return same;
  const main = mockOpening(line.opening)?.main.uci.join(" ") === line.moves.join(" ");
  const added = { ...make(line, 0, main), added_at: Date.now(), due_at: Date.now() };
  learned = [added, ...list];
  return added;
}

export function mockUnlearn(id: number) {
  learned = mockLearned().filter((l) => l.id !== id);
}

const STEPS = [1, 3, 7, 21, 60];

export function mockFinish(a: LearnedAttempt): LearnedLine | null {
  const l = mockLearned().find((x) => x.id === a.line_id);
  if (!l) return null;
  const now = Date.now();
  const due = l.step === 0 || (l.due_at ?? 0) <= now;
  const step = a.result === "solved" ? (due ? Math.min(l.step + 1, 5) : l.step) : 1;
  const after = { ...l, last_at: now, attempts: l.attempts + 1, last_result: a.result, step, due_at: a.result !== "solved" || due ? now + STEPS[step - 1] * DAY : l.due_at };
  learned = mockLearned().map((x) => (x.id === l.id ? after : x));
  return after;
}

/** Playing on in the browser: every move is fine ("Good"); the reply is the first legal move. */
export function mockPlayOn(moves: string[], uci: string | null, reply: boolean): PlayOnStep {
  const all = uci ? [...moves, uci] : moves;
  return { class: uci ? "good" : null, accepted: true, best: null, reply: reply ? (answerAfter(all)?.uci ?? null) : null };
}
