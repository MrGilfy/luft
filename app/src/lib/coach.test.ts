import { describe, expect, it } from "vitest";
import { closingLine, GameVoice, gameNumbers, hash, HUNCHES, NOTES_PER_MOVE, quietWords, TERM_IDS, voiceGame, type GameNumbers, type RatedMove } from "./coach";
import { sentences, type Segment } from "./explain";
import { en } from "./i18n/en";
import { fmt } from "./i18n";
import type { Fact, FactLine, MoveClassId, PieceAt } from "./ipc";

const to = (san: string) => [...san.matchAll(/[a-h][1-8]/g)].at(-1)?.[0] ?? "a2";
const line = (san: string[], key: number, motif: number | null = null, from_ply = 22): FactLine => ({ from_ply, san, uci: san.map((x) => "a1" + to(x)), key, motif });
const p = (piece: PieceAt["piece"], square: string, color: PieceAt["color"] = "black"): PieceAt => ({ piece, square, color });
const text = (segments: Segment[]) => segments.map((s) => ("text" in s ? s.text : "better" in s ? `{${s.san}}` : s.key ? `[*${s.san}*]` : `[${s.san}]`)).join("");
const moves = (segments: Segment[]) => segments.flatMap((s) => ("move" in s ? [`${s.move}:${s.san}:${s.key}`] : []));

/** The white knight on c3 left hanging: Bxc3 takes it. */
const hanging: Fact = {
  kind: "losesMaterial", amount: 3, trade: { won: [p("knight", "c3", "white")], gave: [] }, piece: p("knight", "c3", "white"), already: false, line: line(["Bxc3", "bxc3"], 0),
  motif: { kind: "hanging", piece: p("knight", "c3", "white"), by: p("bishop", "b4"), defended: false, moved: false },
};

const placeholders = (t: string) => [...new Set(t.match(/\{\w+\}/g) ?? [])].sort();

/** A catalog group's templates by key, the groups' keys as `group.key`. */
type Tree = { [key: string]: string | readonly string[] | Tree };
const at = (tree: Tree, key: string): unknown => key.split(".").reduce<unknown>((t, k) => (t as Tree | undefined)?.[k], tree);
const keys = (tree: Tree, prefix = ""): string[] =>
  Object.entries(tree).flatMap(([k, v]) => (typeof v === "string" || Array.isArray(v) ? [prefix + k] : keys(v as Tree, `${prefix}${k}.`)));

/** The standard templates that are whole sentences (a voice may replace them); the rest are
 *  parts of a sentence: the motif's clause, the reason after an only move, names and words. */
const SENTENCES = keys(en.explain as unknown as Tree).filter(
  (k) =>
    typeof at(en.explain as unknown as Tree, k) === "string" &&
    !k.startsWith("short.") && !k.startsWith("motifNames.") && !k.startsWith("pieces") && !k.startsWith("material.") &&
    !/^after/.test(k) &&
    !["pieceOn", "and", "the", "andList", "fork", "skewer", "discovered", "discoveredCheck", "pin", "forkBy", "removesDefender", "deflection", "threat", "pinBreaks", "skewerBy", "trapped", "pinBy", "lineAfter", "lineInstead", "lineHint", "keyMove"].includes(k) &&
    !(k.startsWith("positional.") && !["positional.leftWith", "positional.gets", "positional.leftWithAndGets"].includes(k)),
);

/** Parts of a sentence a voice may replace too: the only move's reasons that say "the opponent". */
const CLAUSES = ["afterMate", "afterMateLong"];

describe("Burl's templates", () => {
  const burl = en.coaches.burl;
  const standard = en.explain as unknown as Tree;
  const all = (["you", "them"] as const).flatMap((who) => keys(burl[who] as unknown as Tree).flatMap((key) => (at(burl[who] as unknown as Tree, key) as readonly string[]).map((l) => ({ who, key, l }))));

  it("replace a standard template with exactly its placeholders", () => {
    expect(all.length).toBeGreaterThan(80);
    for (const { who, key, l } of all) {
      const std = at(standard, key);
      expect(typeof std, `${who}.${key}: no standard template`).toBe("string");
      expect([...SENTENCES, ...CLAUSES], `${who}.${key}: not a whole sentence`).toContain(key);
      if (CLAUSES.includes(key)) expect(l, `${who}.${key}: a clause`).toMatch(/^[a-z].*[^.]$/);
      expect(placeholders(l), `${who}.${key}: ${l}`).toEqual(placeholders(std as string));
    }
  });

  it("have a version of every sentence, for your moves and your opponent's", () => {
    expect(SENTENCES.length).toBeGreaterThan(70);
    for (const who of ["you", "them"] as const) {
      const missing = SENTENCES.filter((k) => !(at(burl[who] as unknown as Tree, k) as readonly string[] | undefined)?.length);
      expect(missing, who).toEqual([]);
    }
  });

  it("name nothing of their own and never start with a move", () => {
    for (const { who, key, l } of all) {
      const bare = l.replace(/\{\w+\}/g, "");
      expect(bare, `${who}.${key}`).not.toMatch(/\b[a-h][1-8]\b/);
      expect(bare, `${who}.${key}`).not.toMatch(/\b(?:[KQRBN][a-h1-8]?x?[a-h][1-8]|O-O)/);
      expect(l.startsWith("{"), `${who}.${key} starts with a placeholder`).toBe(false);
    }
    for (const l of [...burl.quiet, ...Object.values(burl.closing).flat()]) expect(l.replace(/\{\w+\}/g, "")).not.toMatch(/\b[a-h][1-8]\b/);
  });

  it("have five or more variants for the facts said most", () => {
    // The most frequent sentences in real games, both sides.
    const frequent = ["worse", "unpunished", "nowLosing", "advantageGone", "winSlips", "takesBack", "lossMotif", "loses", "missedWins", "hanging", "hangingMoved", "stillHanging", "takenByCheaper", "missedMotif", "missedFree", "missedByCheaper"];
    for (const who of ["you", "them"] as const) {
      for (const key of frequent) expect((burl[who] as unknown as Record<string, readonly string[]>)[key].length, `${who}.${key}`).toBeGreaterThanOrEqual(5);
    }
    for (const key of ["onlyHolds", "onlyKeepsWin", "allowsMate", "missedMate1"]) expect((burl.you as unknown as Record<string, readonly string[]>)[key].length, key).toBeGreaterThanOrEqual(5);
    expect(burl.quiet.length).toBeGreaterThanOrEqual(10);
  });

  it("never start a sentence with a placeholder, nor swear or talk about ratings", () => {
    const lines = [...all.map((x) => x.l), ...burl.quiet, ...Object.values(burl.closing).flat()];
    for (const l of lines) {
      expect(l, l).not.toMatch(/(^|[.!?] )\{/);
      expect(l.toLowerCase(), l).not.toMatch(/\b(rating|elo|damn|hell|stupid|idiot|dumb|meow)\b/);
    }
  });
});

describe("Burl's voice", () => {
  it("says the same facts as the standard sentence, in his words", () => {
    const voice = new GameVoice(7);
    voice.who = "you";
    const plain = sentences([hanging], "white", "blunder")[0];
    const his = sentences([hanging], "white", "blunder", voice)[0];
    expect(text(plain.segments)).toBe("This leaves the knight on c3 hanging: [*Bxc3*] takes it.");
    expect(en.coaches.burl.you.hanging.map((l) => l.replace("{piece}", "knight on c3").replace("{move}", "[*Bxc3*]"))).toContain(text(his.segments));
    expect(moves(his.segments)).toEqual(moves(plain.segments));
    expect(his.line).toBe(plain.line);
    expect(his.coach).toBe(true);
    expect(plain.coach).toBeUndefined();
  });

  it("talks about your opponent's moves as theirs, and keeps the standard tone when your side is unknown", () => {
    const voice = new GameVoice(7);
    voice.who = "them";
    expect(text(sentences([hanging], "white", "blunder", voice)[0].segments)).toMatch(/^(Your opponent|A gift from the other side)/);
    voice.who = null;
    const neutral = sentences([hanging], "white", "blunder", voice)[0];
    expect(text(neutral.segments)).toBe("This leaves the knight on c3 hanging: [*Bxc3*] takes it.");
    expect(neutral.coach).toBe(false);
  });

  it("keeps the parts of a sentence in the standard words: the motif's clause", () => {
    const voice = new GameVoice(1);
    voice.who = "you";
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: { won: [p("rook", "a8", "white")], gave: [] }, piece: p("rook", "a8", "white"), already: false, line: line(["Nc7+", "Kd1", "Nxa8"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c7"), targets: [p("king", "e8", "white"), p("rook", "a8", "white")], check: true },
    };
    const said = text(sentences([fork], "white", "blunder", voice)[0].segments);
    expect(said).toContain("a fork: [Nc7+] attacks the king on e8 and the rook on a8");
    expect(en.coaches.burl.you.lossMotif.some((l) => said.startsWith(l.slice(0, l.indexOf("{"))))).toBe(true);
  });

  it("says who mates in an only move's reason: your opponent, or you", () => {
    const voice = new GameVoice(2);
    const only: Fact = {
      kind: "onlyMove", line: line(["Kd4", "Rh4+", "Ke5", "Re4#"], 3, null, 100), best: { kind: "cp", value: 0 }, second: { kind: "mate", value: 2 },
      reason: { kind: "allowsMate", moves: 2, back_rank: false, line: line(["Rh4+", "Ke5", "Re4#"], 2, null, 101) },
    };
    const long: Fact = { ...only, reason: { kind: "allowsMate", moves: 9, back_rank: false, line: null } };
    const said = (f: Fact) => text(sentences([f], "black", "great", voice)[0].segments);
    voice.who = "them";
    expect(said(only)).toContain("after [Kd4] instead, you'd mate in 2, ending with [*Re4#*]");
    expect(said(long)).toContain("after [Kd4] instead, you'd mate by force (mate in 9)");
    voice.who = "you";
    expect(said(only)).toContain("after [Kd4] instead, your opponent mates in 2, ending with [*Re4#*]");
    expect(said(long)).toContain("after [Kd4] instead, your opponent mates by force (mate in 9)");
  });

  it("says the less certain remark in his words, still marked as less certain", () => {
    const voice = new GameVoice(3);
    voice.who = "you";
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "doubledPawns", file: "c", isolated: false }] };
    const said = sentences([pos], "white", "inaccuracy", voice)[0];
    expect(said.unsure).toBe(true);
    expect(said.coach).toBe(true);
    const lines = en.coaches.burl.you.positional.leftWith.map((l) => l.replace("{side}", "White").replace("{list}", "doubled pawns on the c-file"));
    expect(lines).toContain(text(said.segments));
    expect(text(sentences([pos], "white", "inaccuracy")[0].segments)).toBe("After the line, White is left with doubled pawns on the c-file.");
  });

  it("keeps the less certain remarks short: a hedge and the standard sentence, nothing after it", () => {
    for (const who of ["you", "them"] as const) {
      for (const [key, lines] of Object.entries(en.coaches.burl[who].positional)) {
        const std = (en.explain.positional as Record<string, string>)[key];
        for (const l of lines) expect(l.endsWith(std.replace(/^After/, "after")) || l.endsWith(std), `${who}.positional.${key}: ${l}`).toBe(true);
      }
    }
  });

  it("says at most two less certain remarks a game, yours first, and leaves the move's other sentences", () => {
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -120 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "isolatedPawn", file: "d" }] };
    const ms: RatedMove[] = Array.from({ length: 12 }, (_, i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", class: "mistake" }));
    for (let game = 1; game <= 20; game++) {
      const v = voiceGame(game, "white", ms, () => [swing, pos]);
      const kept = ms.filter((x) => v.said.get(x.ply)!.some((s) => s.unsure));
      expect(kept.length).toBe(HUNCHES);
      expect(kept.every((x) => x.color === "white")).toBe(true);
      expect(ms.every((x) => v.said.get(x.ply)![0].coach)).toBe(true);
      expect(voiceGame(game, "white", ms, () => [swing, pos]).said).toEqual(v.said);
    }
    // Fewer of yours: your opponent's fill up; none dropped in the standard tone (side unknown).
    const one = (ply: number) => (ply === 2 || ply === 3 || ply === 5 ? [swing, pos] : [swing]);
    const v = voiceGame(4, "black", ms, one);
    expect(ms.filter((x) => v.said.get(x.ply)!.some((s) => s.unsure)).map((x) => x.ply)).toContain(2);
    expect([...v.said.values()].filter((s) => s.some((x) => x.unsure)).length).toBe(2);
    expect([...voiceGame(4, null, ms, () => [swing, pos]).said.values()].filter((s) => s.some((x) => x.unsure)).length).toBe(12);
  });

  it("says draws, material won back, promotions and the rest of a big drop", () => {
    const voice = new GameVoice(5);
    voice.who = "them";
    const l = line(["Qxh7+", "Kxh7"], 1, null, 40);
    const draw: Fact[] = [{ kind: "sacrifice", piece: p("queen", "h7", "white"), line: l }, { kind: "draws", how: "stalemate", line: l }];
    const said = sentences(draw, "white", "great", voice);
    expect(said.map((x) => x.coach)).toEqual([true, true]);
    const them = en.coaches.burl.them;
    expect(them.returnStalemateAtOnce).toContain(text(said[1].segments));
    const back: Fact = { kind: "winsMaterial", amount: 3, trade: null, piece: p("bishop", "e5"), motif: null, back: true, line: line(["Nxe5"], 0) };
    expect(them.winsBack.map((l) => l.replace("{move}", "[*Nxe5*]").replace("{piece}", "bishop on e5"))).toContain(text(sentences([back], "white", "great", voice)[0].segments));
    const promo: Fact = { kind: "promotes", pawn: p("pawn", "d7", "white"), square: "d8", line: line(["d8=Q"], 0) };
    expect(them.promotes.map((l) => l.replace("{move}", "[*d8=Q*]").replace("{pawn}", "pawn on d7"))).toContain(text(sentences([promo], "white", "brilliant", voice)[0].segments));
    voice.who = "you";
    const swing: Fact[] = [hanging, { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -540 } }];
    const part = sentences(swing, "white", "blunder", voice)[1];
    expect(part.coach).toBe(true);
    expect(text(part.segments)).toMatch(/^(And that's only part of it|That's not even all of it): .*−5\.4/);
  });

  it("fixes each move's words by the game, and uses every variant before repeating one", () => {
    const ms: RatedMove[] = Array.from({ length: en.coaches.burl.you.hanging.length + 1 }, (_, i) => ({ ply: 5 + 4 * i, color: "white" as const, class: "blunder" as const }));
    const run = (game: number) => {
      const v = voiceGame(game, "white", ms, () => [hanging]);
      return ms.map((x) => text(v.said.get(x.ply)![0].segments));
    };
    expect(run(42)).toEqual(run(42));
    const said = run(42);
    const n = en.coaches.burl.you.hanging.length;
    expect(new Set(said.slice(0, n)).size).toBe(n);
    expect(said[n]).toBe(said[0]);
    // Another game may start elsewhere in the order.
    const starts = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((g) => run(g)[0]));
    expect(starts.size).toBeGreaterThan(1);
  });

  it("speaks only in your games' explained moves, not the others", () => {
    const ms: RatedMove[] = [{ ply: 1, color: "white", class: "book" }, { ply: 2, color: "black", class: "blunder" }];
    const v = voiceGame(3, "white", ms, (ply) => (ply === 2 ? [hanging] : []));
    expect([...v.said.keys()]).toEqual([2]);
    expect(v.said.get(2)![0].coach).toBe(true);
  });
});

describe("Burl's rare word after a good move", () => {
  const good = (n: number, cls: MoveClassId = "best"): RatedMove[] => Array.from({ length: n }, (_, i) => ({ ply: 2 * i + 1, color: "white", class: cls }));

  it("comes about once in five to ten good moves, the first within six", () => {
    for (let game = 1; game <= 50; game++) {
      const words = quietWords(game, good(60));
      const at = good(60).map((x, i) => (words.has(x.ply) ? i : -1)).filter((i) => i >= 0);
      expect(at[0]).toBeLessThan(6);
      for (let k = 1; k < at.length; k++) {
        expect(at[k] - at[k - 1]).toBeGreaterThanOrEqual(5);
        expect(at[k] - at[k - 1]).toBeLessThanOrEqual(10);
      }
      expect(quietWords(game, good(60))).toEqual(words);
    }
  });

  it("is never said after Book or Forced moves, nor after your opponent's", () => {
    const ms: RatedMove[] = [...good(20, "book"), ...good(20, "forced").map((x) => ({ ...x, ply: x.ply + 100 })), ...good(20).map((x) => ({ ...x, ply: x.ply + 200, color: "black" as const }))];
    expect(voiceGame(9, "white", ms, () => []).quiet.size).toBe(0);
    expect(voiceGame(9, null, good(30), () => []).quiet.size).toBe(0);
    expect(voiceGame(9, "white", good(30), () => []).quiet.size).toBeGreaterThan(0);
  });

  it("does not repeat a line before all were said", () => {
    const words = [...quietWords(5, good(400)).values()];
    const n = en.coaches.burl.quiet.length;
    expect(new Set(words.slice(0, n)).size).toBe(n);
  });
});

describe("Burl's closing line", () => {
  const base: GameNumbers = { blunders: 0, mistakes: 1, misses: 0, theirBlunders: 0, accuracy: 80, result: "win" };
  const c = en.coaches.burl.closing;
  const pick = (lines: readonly string[], game: number, key: string) => lines[hash(`${game}:closing:${key}`) % lines.length];

  it("picks the line that fits your numbers", () => {
    expect(closingLine(1, { ...base, blunders: 3 })).toBe(fmt(pick(c.blunders, 1, "blunders"), { n: 3 }));
    expect(closingLine(1, { ...base, mistakes: 0 })).toBe(pick(c.clean, 1, "clean"));
    expect(closingLine(1, { ...base, mistakes: 0, accuracy: 93.27 })).toBe(c.accuracy[0].replace("{accuracy}", "93.3"));
    expect(closingLine(1, { ...base, blunders: 1, theirBlunders: 2 })).toBe(fmt(c.theirBlunders[0], { n: 2 }));
    expect(closingLine(1, { ...base, result: "loss", theirBlunders: 2 })).toBe(pick(c.loss, 1, "loss"));
    expect(closingLine(1, { ...base, result: "draw" })).toBe(pick(c.draw, 1, "draw"));
    expect(closingLine(1, base)).toBe(pick(c.win, 1, "win"));
    expect(closingLine(1, null)).toBeNull();
  });

  it("counts your numbers from the review's moves", () => {
    const ms: RatedMove[] = [
      { ply: 1, color: "white", class: "blunder" },
      { ply: 2, color: "black", class: "blunder" },
      { ply: 3, color: "white", class: "miss" },
      { ply: 4, color: "black", class: "blunder" },
    ];
    expect(gameNumbers("white", ms, 71.5, "1-0")).toEqual({ blunders: 1, mistakes: 0, misses: 1, theirBlunders: 2, accuracy: 71.5, result: "win" });
    expect(gameNumbers("black", ms, 60, "1-0")?.result).toBe("loss");
    expect(gameNumbers("black", ms, 60, "1/2-1/2")?.result).toBe("draw");
    expect(gameNumbers(null, ms, 60, "1-0")).toBeNull();
  });
});

describe("Mila's templates", () => {
  const mila = en.coaches.mila;
  const standard = en.explain as unknown as Tree;
  const all = (["you", "them"] as const).flatMap((who) => keys(mila[who] as unknown as Tree).flatMap((key) => (at(mila[who] as unknown as Tree, key) as readonly string[]).map((l) => ({ who, key, l }))));
  const lines = [...all.map((x) => x.l), ...mila.quiet, ...Object.values(mila.closing).flat(), ...mila.better.you, ...mila.better.them];

  it("replace a standard template with exactly its placeholders, for every sentence on both sides", () => {
    for (const { who, key, l } of all) {
      const std = at(standard, key);
      expect(typeof std, `${who}.${key}: no standard template`).toBe("string");
      expect([...SENTENCES, ...CLAUSES], `${who}.${key}: not a whole sentence`).toContain(key);
      if (CLAUSES.includes(key)) expect(l, `${who}.${key}: a clause`).toMatch(/^[a-z].*[^.]$/);
      expect(placeholders(l), `${who}.${key}: ${l}`).toEqual(placeholders(std as string));
    }
    for (const who of ["you", "them"] as const) {
      const missing = SENTENCES.filter((k) => !(at(mila[who] as unknown as Tree, k) as readonly string[] | undefined)?.length);
      expect(missing, who).toEqual([]);
    }
    for (const l of [...mila.better.you, ...mila.better.them]) expect(placeholders(l)).toEqual(["{better}"]);
  });

  it("are one short sentence each: no second sentence, no exclamation mark, no move of their own", () => {
    for (const l of lines) {
      const bare = l.replace(/\{\w+(\|[^}]*)?\}/g, "X");
      expect(bare, l).not.toMatch(/[.?!] \S/);
      expect(l, l).not.toContain("!");
      expect(bare.split(/\s+/).length, l).toBeLessThanOrEqual(22);
      expect(bare, l).not.toMatch(/\b[a-h][1-8]\b/);
      expect(l, l).not.toMatch(/(^|[.?] )\{/);
    }
  });

  it("have a box for every term, and no term explained in the sentences themselves", () => {
    expect(Object.keys(mila.terms).sort()).toEqual([...TERM_IDS].sort());
    for (const l of lines) expect(l, l).not.toMatch(/\bmeans\b/);
  });
});

describe("Mila's voice", () => {
  const blunder = (ply: number, color: "white" | "black" = "white"): RatedMove => ({ ply, color, class: "blunder" });
  const said = (v: ReturnType<typeof voiceGame>, ply: number) => v.said.get(ply)!.map((s) => text(s.segments)).join(" ");

  it("says the better move as a button after a mistake, yours and your opponent's", () => {
    const v = voiceGame(3, "white", [blunder(5), blunder(6, "black")], () => [hanging], { coach: "mila", better: (ply) => (ply === 5 ? "Nd5" : "Qe2") });
    const mine = v.said.get(5)!;
    expect(mine.at(-1)!.segments.some((s) => "better" in s && s.san === "Nd5")).toBe(true);
    expect(en.coaches.mila.better.you.map((l) => l.replace("{better}", "{Nd5}"))).toContain(text(mine.at(-1)!.segments));
    expect(said(v, 6)).toContain("Better for your opponent was {Qe2}.");
    expect(mine.every((s) => s.coach)).toBe(true);
  });

  it("does not say the better move twice when her sentence already names it, nor after a good move", () => {
    const missed: Fact = { kind: "missedMaterial", amount: 3, trade: null, piece: p("knight", "c3", "white"), motif: { kind: "hanging", piece: p("knight", "c3", "white"), by: p("bishop", "b4"), defended: false, moved: false }, line: line(["Bxc3"], 0) };
    const v = voiceGame(3, "black", [{ ply: 6, color: "black", class: "miss" }], () => [missed], { coach: "mila", better: () => "Bxc3" });
    expect(v.said.get(6)!.some((s) => s.segments.some((seg) => "better" in seg))).toBe(false);
    const good = voiceGame(3, "white", [{ ply: 5, color: "white", class: "great" }], () => [hanging], { coach: "mila", better: () => "Nd5" });
    expect([...good.said.values()].flat().some((s) => s.segments.some((seg) => "better" in seg))).toBe(false);
  });

  it("says at most three sentences a move, the better move included", () => {
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -540 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "isolatedPawn", file: "d" }] };
    const ms = Array.from({ length: 10 }, (_, i) => blunder(i + 1, i % 2 ? "black" : "white"));
    for (let game = 1; game <= 20; game++) {
      const v = voiceGame(game, "white", ms, () => [hanging, swing, pos], { coach: "mila", better: () => "Nd5" });
      for (const x of ms) expect(v.said.get(x.ply)!.length).toBeLessThanOrEqual(3);
      // The fact itself always comes first.
      for (const x of ms) expect(v.said.get(x.ply)![0].segments.some((s) => "move" in s)).toBe(true);
    }
  });

  it("says at most one less certain remark a game, where it fits", () => {
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -120 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "doubledPawns", file: "c", isolated: false }] };
    const ms = Array.from({ length: 12 }, (_, i) => ({ ply: i + 1, color: (i % 2 ? "black" : "white") as "white" | "black", class: "mistake" as const }));
    for (let game = 1; game <= 20; game++) {
      const v = voiceGame(game, "white", ms, () => [swing, pos], { coach: "mila", better: () => "Nd5" });
      expect([...v.said.values()].filter((s) => s.some((x) => x.unsure)).length).toBe(1);
    }
  });

  it("explains each term once a game, at most two a move, and marks the term in the sentence", () => {
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: { won: [p("rook", "a8", "white")], gave: [] }, piece: p("rook", "a8", "white"), already: false, line: line(["Nc7+", "Kd1", "Nxa8"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c7"), targets: [p("king", "e8", "white"), p("rook", "a8", "white")], check: true },
    };
    const ms = [blunder(5), blunder(9), blunder(13)];
    const v = voiceGame(8, "white", ms, (ply) => (ply === 9 ? [fork] : [hanging]), { coach: "mila", better: () => "Nd5" });
    expect(v.notes.get(5)!.map((n) => n.term)).toEqual(["hanging"]);
    expect(v.notes.get(9)!.map((n) => n.term)).toEqual(["fork"]);
    // Hanging again at move 13: underlined, no second box.
    expect(v.notes.has(13)).toBe(false);
    expect(v.said.get(13)![0].segments.some((s) => "term" in s && s.term === "hanging")).toBe(true);
    for (const notes of v.notes.values()) expect(notes.length).toBeLessThanOrEqual(NOTES_PER_MOVE);
    expect(v.notes.get(5)![0].note).toBe(en.coaches.mila.terms.hanging.note);
  });

  it("keeps the standard tone when your side is unknown, and Burl stays as he was", () => {
    const v = voiceGame(3, null, [blunder(5)], () => [hanging], { coach: "mila", better: () => "Nd5" });
    expect(text(v.said.get(5)![0].segments)).toBe("This leaves the knight on c3 hanging: [*Bxc3*] takes it.");
    expect(v.said.get(5)!.length).toBe(1);
    expect(v.notes.size).toBe(0);
    const burl = voiceGame(3, "white", [blunder(5)], () => [hanging], { better: () => "Nd5" });
    expect(burl.coach).toBe("burl");
    expect(burl.said.get(5)!.some((s) => s.segments.some((seg) => "better" in seg || ("term" in seg && seg.term)))).toBe(false);
    expect(burl.notes.size).toBe(0);
  });

  it("has her own rare words and closing lines", () => {
    const good = Array.from({ length: 30 }, (_, i) => ({ ply: 2 * i + 1, color: "white" as const, class: "best" as const }));
    for (const w of quietWords(4, good, "mila").values()) expect(en.coaches.mila.quiet).toContain(w);
    const n: GameNumbers = { blunders: 3, mistakes: 0, misses: 0, theirBlunders: 0, accuracy: 60, result: "loss" };
    expect(closingLine(1, n, "mila")).toBe(fmt(en.coaches.mila.closing.blunders[0], { n: 3 }));
  });
});
