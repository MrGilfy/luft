import { describe, expect, it } from "vitest";
import { closingLine, GameVoice, gameNumbers, hash, HUNCHES, MOST, NOTES_PER_MOVE, TERM_IDS, voiceGame, type GameNumbers, type RatedMove } from "./coach";
import { sentenceCount, sentences, type Board, type Segment } from "./explain";
import { en } from "./i18n/en";
import { fmt } from "./i18n";
import type { Does, Fact, FactLine, MoveClassId, PieceAt } from "./ipc";

const to = (san: string) => [...san.matchAll(/[a-h][1-8]/g)].at(-1)?.[0] ?? "a2";
const line = (san: string[], key: number, motif: number | null = null, from_ply = 22): FactLine => ({ from_ply, san, uci: san.map((x) => "a1" + to(x)), key, motif });
const p = (piece: PieceAt["piece"], square: string, color: PieceAt["color"] = "black"): PieceAt => ({ piece, square, color });
const text = (segments: Segment[]) => segments.map((s) => s.text).join("");
const fill = (l: string, values: Record<string, string>) => {
  const t = fmt(l, values);
  return t.replace(/(^|[.!?]\s+)([a-z])/g, (_, b: string, c: string) => b + c.toUpperCase());
};

/** The white knight on c3, guarded, but a pawn can take it: a situation the coaches word themselves. */
const cheap: Fact = {
  kind: "losesMaterial", amount: 3, trade: { won: [p("knight", "c3", "white")], gave: [] }, piece: p("knight", "c3", "white"), already: false, line: line(["Bxc3", "bxc3"], 0),
  motif: { kind: "hanging", piece: p("knight", "c3", "white"), by: p("pawn", "b4"), defended: true, moved: false },
};

/** The keys whose situations have whole lines of their own (`coach-lines.ts`). */
const REPLACED = {
  you: ["hanging", "stillHanging", "loses", "losesLater", "lossMotif", "missedFree", "missedWins", "missedMotif", "takesBack", "allowsMate1", "allowsMate", "allowsBackRank", "allowsPromotion", "missedMate1", "missedMate", "missedBackRank", "missedPromotion", "grab"],
  them: ["hanging", "stillHanging", "missedFree", "missedByCheaper", "missedWins", "missedMotif"],
};

const placeholders = (t: string) => [...new Set(t.match(/\{\w+\}/g) ?? [])].sort();

/** A catalog group's lines by key, nested groups as `group.key`. */
type Tree = { [key: string]: readonly string[] | Tree };
const at = (tree: Tree, key: string): unknown => key.split(".").reduce<unknown>((t, k) => (t as Tree | undefined)?.[k], tree);
const keys = (tree: Tree, prefix = ""): string[] => Object.entries(tree).flatMap(([k, v]) => (Array.isArray(v) ? [prefix + k] : keys(v as Tree, `${prefix}${k}.`)));
const plain = en.explain.plain as unknown as Tree;
const PLAIN = keys(plain);

for (const id of ["burl", "mila"] as const) {
  const coach = en.coaches[id];
  const all = (["you", "them"] as const).flatMap((who) => keys(coach[who] as unknown as Tree).flatMap((key) => (at(coach[who] as unknown as Tree, key) as readonly string[]).map((l) => ({ who, key, l }))));
  const lines = [...all.map((x) => x.l), ...Object.values(coach.closing).flat()];

  describe(`${coach.name}'s lines`, () => {
    it("replace a plain line with no placeholder it could not fill, for every fact on both sides", () => {
      for (const { who, key, l } of all) {
        if (key.startsWith("tails.")) {
          // A quip added to an explanation: no placeholder, and a full sentence of its own.
          expect(placeholders(l), `${who}.${key}: ${l}`).toEqual([]);
          expect(l, l).toMatch(/^[A-Z].*[.!?]$/);
          continue;
        }
        expect(PLAIN, `${who}.${key}: no plain line`).toContain(key);
        const known = placeholders((at(plain, key) as readonly string[]).join(" "));
        for (const ph of placeholders(l)) expect(known, `${who}.${key}: ${l}`).toContain(ph === "{n}" ? (known.includes("{moves}") ? "{moves}" : ph) : ph);
      }
      for (const who of ["you", "them"] as const) {
        const missing = PLAIN.filter((k) => !(at(coach[who] as unknown as Tree, k) as readonly string[] | undefined)?.length);
        expect(missing.sort(), who).toEqual([...REPLACED[who]].sort());
      }
    });

    it("name no move or square of their own, and never start a sentence with a placeholder of a number", () => {
      for (const l of lines) {
        const bare = l.replace(/\{\w+(\|[^}]*)?\}/g, "");
        expect(bare, l).not.toMatch(/\b[a-h][1-8]\b/);
        expect(bare, l).not.toMatch(/\b(?:[KQRBN][a-h1-8]?x?[a-h][1-8]|O-O)/);
        expect(l, l).not.toMatch(/(^|[.!?] )\{n\}/);
      }
    });

    it("say at most two sentences a line, and a quip in one", () => {
      for (const { key, l } of all) expect(sentenceCount(l), l).toBeLessThanOrEqual(key.startsWith("tails.") ? 1 : 2);
    });

    it("never swear, talk about ratings or name another coach", () => {
      for (const l of lines) expect(l.toLowerCase(), l).not.toMatch(/\b(rating|elo|damn|hell|stupid|idiot|dumb|meow|mittens)\b/);
    });
  });
}

describe("Burl's lines", () => {
  const burl = en.coaches.burl;
  const moves = (["you", "them"] as const).flatMap((who) => keys(burl[who] as unknown as Tree).flatMap((key) => at(burl[who] as unknown as Tree, key) as readonly string[]));

  it("keep the park out of his move lines", () => {
    for (const l of [...moves, ...Object.values(burl.closing).flat()]) expect(l.toLowerCase(), l).not.toMatch(/\b(park|bench|pigeons?|in my day|back then|glory|tournament)\b/);
  });

  it("are not too tame after inaccuracies and mistakes", () => {
    for (const tame of ["Not terrible. Not good either.", "A little sloppy. You'll live."]) expect(moves).not.toContain(tame);
  });

  it("have several variants for the lines said most", () => {
    const you = burl.you as unknown as Record<string, readonly string[]>;
    expect(you.takenByCheaper.length).toBeGreaterThanOrEqual(4);
    for (const key of ["good", "worse", "worseBig"] as const) expect(burl.you.tails[key].length, key).toBeGreaterThanOrEqual(5);
  });
});

describe("Burl's own explanations", () => {
  const own = (en.coaches.burl as unknown as { explain: Tree }).explain;
  const plainOf = (key: string) => (at(en.explain as unknown as Tree, key.replace(/Takes$/, "")) ?? at(en.explain as unknown as Tree, key.replace(/\.[a-z]+$/i, ".act"))) as readonly string[] | Tree;

  it("are one sentence each, with no placeholder the plain wording does not fill", () => {
    for (const key of keys(own)) {
      const known = new Set(placeholders(JSON.stringify(plainOf(key) ?? "")));
      for (const k of ["{piece}", "{act}", "{target}", "{owner}", "{instead}", "{can}", "{done}"]) known.add(k);
      for (const l of at(own, key) as readonly string[]) {
        expect(sentenceCount(l), l).toBe(1);
        for (const ph of placeholders(l)) expect(known.has(ph), `${key}: ${l}`).toBe(true);
        expect(l).not.toMatch(/\b[a-h][1-8]\b/);
      }
    }
  });
});

describe("Mila's lines", () => {
  const mila = en.coaches.mila;
  const all = (["you", "them"] as const).flatMap((who) => keys(mila[who] as unknown as Tree).flatMap((key) => at(mila[who] as unknown as Tree, key) as readonly string[]));

  it("are short: at most two sentences, 22 words and one exclamation mark each", () => {
    for (const l of [...all, ...Object.values(mila.hints)]) {
      const bare = l.replace(/\{\w+(\|[^}]*)?\}/g, "X");
      expect(bare.split(/[.?!](?:\s|$)/).filter((x) => x.trim()).length, l).toBeLessThanOrEqual(2);
      expect(bare.split(/\s+/).length, l).toBeLessThanOrEqual(22);
      expect((l.match(/!/g) ?? []).length, l).toBeLessThanOrEqual(1);
    }
  });

  it("have a box for every term, and her hints name no move", () => {
    expect(Object.keys(mila.terms).sort()).toEqual([...TERM_IDS].sort());
    for (const h of Object.values(mila.hints)) {
      expect(h).not.toMatch(/\b[a-h][1-8]\b/);
      expect(placeholders(h).filter((x) => x !== "{piece}")).toEqual([]);
      // No "it" that could point anywhere.
      expect(h).not.toMatch(/\bit\b/i);
    }
  });
});

describe("a coach's voice", () => {
  it("says the same fact as the plain sentence, in the coach's words", () => {
    const voice = new GameVoice(7);
    voice.who = "you";
    const board: Board = { user: "white" };
    const plainSaid = sentences([cheap], "white", "blunder", null, board)[0];
    const his = sentences([cheap], "white", "blunder", voice, board)[0];
    expect(text(plainSaid.segments)).toBe("Their pawn can now take your knight.");
    expect(en.coaches.burl.you.takenByCheaper.map((l) => fill(l, { piece: "your knight", by: "their pawn" }))).toContain(text(his.segments));
    expect(his.line).toBe(plainSaid.line);
    expect(his.coach).toBe(true);
    expect(plainSaid.coach).toBeUndefined();
  });

  it("talks about your opponent's moves as theirs, and keeps the plain voice when your side is unknown", () => {
    const voice = new GameVoice(7);
    voice.who = "them";
    const said = text(sentences([cheap], "white", "blunder", voice, { user: "black" })[0].segments);
    expect(en.coaches.burl.them.takenByCheaper.map((l) => fill(l, { piece: "their knight", by: "your pawn" }))).toContain(said);
    voice.who = null;
    const neutral = sentences([cheap], "white", "blunder", voice, null)[0];
    expect(text(neutral.segments)).toBe("Black's pawn can now take White's knight.");
    expect(neutral.coach).toBe(false);
  });

  it("fixes each move's words by the game, says none twice in it, and then keeps quiet", () => {
    const n = en.coaches.burl.you.takenByCheaper.length;
    const ms: RatedMove[] = Array.from({ length: n + 1 }, (_, i) => ({ ply: 5 + 4 * i, color: "white" as const, class: "blunder" as const }));
    const run = (game: number) => {
      const v = voiceGame(game, "white", ms, () => [cheap]);
      return ms.map((x) => text(v.said.get(x.ply)?.[0].segments ?? []));
    };
    expect(run(42)).toEqual(run(42));
    const said = run(42);
    expect(new Set(said.slice(0, n)).size).toBe(n);
    expect(said[n]).toBe("");
    const starts = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((g) => run(g)[0]));
    expect(starts.size).toBeGreaterThan(1);
  });

  it("says nothing that only repeats the class: quiet without a fact, a quip only after an explanation", () => {
    const classes: MoveClassId[] = ["best", "excellent", "good", "book", "forced", "great", "brilliant"];
    const ms: RatedMove[] = classes.flatMap((cls, i) => [{ ply: 2 * i + 1, color: "white" as const, class: cls }, { ply: 2 * i + 2, color: "black" as const, class: cls }]);
    for (const coach of ["burl", "mila", null] as const) {
      expect(voiceGame(9, "white", ms, () => [], { coach }).said.size).toBe(0);
      const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -300 } };
      const bad: RatedMove[] = [{ ply: 1, color: "white", class: "blunder" }, { ply: 2, color: "black", class: "mistake" }];
      expect(voiceGame(9, "white", bad, () => [swing], { coach }).said.size).toBe(0);
    }
  });

  it("says what your move does, adds Burl's quip to it now and then, and tells developing only where it is one of the two that matter most", () => {
    const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const out = (uci: string, develops: string | null, ideas: Does["ideas"] = []): Does => ({ uci, develops, ideas, threatensMate: false });
    const ms: RatedMove[] = [1, 3, 5, 7].map((ply) => ({ ply, color: "white" as const, class: "best" as const }));
    const board = (ply: number): Board => ({ user: "white", fen: START, uci: "g1f3", ply, ideas: { ply, played: out("g1f3", "knight"), best: null, reply: null } });
    for (let game = 1; game <= 10; game++) {
      const v = voiceGame(game, "white", ms, () => [], { coach: "burl", board });
      // Out for the first time, then to a better square; the same again is one too many.
      expect([...v.said.keys()]).toEqual([1, 3]);
      expect([v.lines[1][0].split(".")[0], v.lines[3][0].split(".")[0]]).toEqual(["comesOut", "moreActive"]);
      const plain = voiceGame(game, "white", ms, () => [], { coach: null, board });
      expect(text(plain.said.get(1)![0].segments)).toBe("You bring your knight out.");
    }
    const strong = (ply: number): Board => ({ user: "white", fen: START.replace("q", "1").replace("8/8/8/8", "8/8/3q4/8"), uci: "g1f3", ply, ideas: { ply, played: out("g1f3", "knight", [{ kind: "attacksPiece", target: p("queen", "d4") }]), best: null, reply: null } });
    expect(voiceGame(1, "white", ms, () => [], { coach: "mila", board: strong }).said.size).toBe(4); // an attack is never minor
  });

  it("says at most two sentences a move and two less certain remarks a game, yours first", () => {
    const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -120 } };
    const pos: Fact = { kind: "positional", side: "white", hints: [{ kind: "isolatedPawn", file: "d" }] };
    const ms: RatedMove[] = Array.from({ length: 12 }, (_, i) => ({ ply: i + 1, color: i % 2 ? "black" : "white", class: "mistake" }));
    for (let game = 1; game <= 20; game++) {
      const v = voiceGame(game, "white", ms, () => [cheap, swing, pos]);
      for (const x of ms) expect(sentenceCount((v.said.get(x.ply) ?? []).map((s) => text(s.segments)).join(" "))).toBeLessThanOrEqual(MOST);
      // Another remark each time: the same words never come twice.
      const hints = ["isolatedPawn", "doubledPawns", "passedPawn", "openFile", "kingCover", "bishopPair"] as const;
      const w = voiceGame(game, "white", ms, (ply) => [swing, { ...pos, hints: [{ kind: hints[(ply >> 1) % 6], file: "d", isolated: false }] } as Fact]);
      const kept = ms.filter((x) => w.said.get(x.ply)?.some((s) => s.unsure));
      expect(kept.length).toBe(HUNCHES);
      expect(kept.every((x) => x.color === "white")).toBe(true);
    }
  });
});

describe("after a mistake without a tactic", () => {
  const FEN = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
  const swing: Fact = { kind: "evalSwing", best: { kind: "cp", value: 30 }, played: { kind: "cp", value: -150 } };
  const attack: Does = { uci: "g1f3", develops: "knight", ideas: [{ kind: "attacksPawn", target: p("pawn", "e5") }, { kind: "attacksPiece", target: p("queen", "e5") }], threatensMate: false };
  const board = (ply: number): Board => ({ user: ply % 2 ? "black" : "white", fen: FEN, uci: "f2f3", ply, ideas: { ply, played: null, best: attack, reply: null } });
  const all = (coach: "burl" | "mila" | null, user: "white" | "black") => {
    const ms: RatedMove[] = Array.from({ length: 8 }, (_, i) => ({ ply: 2 * i + 1, color: "white" as const, class: "mistake" as const }));
    const v = voiceGame(5, user, ms, () => [swing], { coach, board: (ply) => ({ ...board(ply), user }) });
    return ms.flatMap((x) => (v.said.get(x.ply) ?? []).slice(0, 1).map((s) => text(s.segments)));
  };

  it("says what the better move would have done in changing words, in every voice", () => {
    for (const coach of ["burl", "mila", null] as const) expect(new Set(all(coach, "white")).size, String(coach)).toBeGreaterThanOrEqual(3);
  });

  it("in Burl's voice never sounds neutral: his words or his quip in every move he talks about, the explanation first", () => {
    const reply: Does = { uci: "d8h4", develops: null, ideas: [{ kind: "takes", piece: p("pawn", "e4", "white") }], threatensMate: false };
    for (const user of ["white", "black"] as const)
      for (let game = 1; game <= 12; game++) {
        const ms: RatedMove[] = Array.from({ length: 6 }, (_, i) => ({ ply: 2 * i + 1, color: "white" as const, class: "blunder" as const }));
        const v = voiceGame(game, user, ms, () => [swing], { coach: "burl", board: (ply) => ({ ...board(ply), user, ideas: { ply, played: null, best: attack, reply } }) });
        for (const x of ms) {
          const said = v.said.get(x.ply);
          if (!said) continue; // the same mistake six times: he runs out of words, and stops
          expect(said.some((s) => s.voiced), `${game} ${x.ply}`).toBe(true);
          // A line of his own is said as it was written.
          if (said.length > 1) expect(sentenceCount(said.map((s) => text(s.segments)).join(" "))).toBeLessThanOrEqual(MOST);
        }
        expect(v.said.size, String(game)).toBeGreaterThanOrEqual(3);
      }
  });

  it("tells your opponent's mistake from your side, never as advice to them", () => {
    for (const said of all(null, "black")) {
      expect(said).not.toMatch(/more important|Better:|needed to/);
      expect(said).toMatch(/^They |could have|missed the chance/);
    }
  });
});

describe("Mila's voice", () => {
  const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const blunder = (ply: number, color: "white" | "black" = "white"): RatedMove => ({ ply, color, class: "blunder" });

  it("adds the idea of the better move after your mistake, never the move, not after your opponent's", () => {
    const lost: Fact = { ...cheap, motif: { kind: "hanging", piece: p("knight", "c3", "white"), by: p("pawn", "d4"), defended: true, moved: true } };
    const board = (ply: number): Board => ({ user: ply === 1 ? "white" : "black", fen: START, uci: "b1c3", best: "b1d2", ply });
    const v = voiceGame(3, "white", [blunder(1)], () => [lost], { coach: "mila", board });
    const s = v.said.get(1)!;
    expect(s.length).toBe(2);
    expect(text(s[1].segments)).toBe("Your knight on c3 was safer on another square.");
    const them = voiceGame(3, "black", [blunder(1)], () => [lost], { coach: "mila", board: () => ({ user: "black", fen: START, uci: "b1c3", best: "b1d2", ply: 1 }) });
    expect(them.said.get(1)!.length).toBe(1);
    expect(voiceGame(3, "white", [blunder(1)], () => [lost], { board }).said.get(1)!.length).toBe(1);
  });

  it("keeps one exclamation mark a move", () => {
    const win: Fact = { kind: "winsMaterial", amount: 5, trade: null, piece: p("rook", "a8"), motif: null, back: false, line: line(["Rxa8"], 0) };
    const only: Fact = { kind: "onlyMove", line: line(["Rxa8"], 0), reason: null, best: { kind: "cp", value: 300 }, second: { kind: "cp", value: 0 } };
    for (let game = 1; game <= 10; game++) {
      const v = voiceGame(game, "white", [{ ply: 5, color: "white", class: "great" }], () => [win, only], { coach: "mila" });
      const all = v.said.get(5)!.map((s) => text(s.segments)).join(" ");
      expect((all.match(/!/g) ?? []).length).toBeLessThanOrEqual(1);
    }
  });

  it("explains each term once a game, at most two a move, and marks it in the sentence", () => {
    const fork: Fact = {
      kind: "losesMaterial", amount: 5, trade: { won: [p("rook", "a1", "white")], gave: [] }, piece: p("rook", "a1", "white"), already: false, line: line(["Nc2+", "Kd1", "Nxa1"], 2, 0),
      motif: { kind: "fork", by: p("knight", "c2"), targets: [p("king", "e1", "white"), p("rook", "a1", "white")], check: true },
    };
    const ms = [blunder(5), blunder(9)];
    const board = (ply: number): Board => ({ user: "white", fen: "4k3/8/8/8/1n6/8/R7/4K3 w - - 0 1", uci: "a2a1", ply });
    const line2: FactLine = { from_ply: 6, san: ["Nc2+", "Kd1", "Nxa1"], uci: ["b4c2", "e1d1", "c2a1"], key: 2, motif: 0 };
    const v = voiceGame(8, "white", ms, () => [{ ...fork, line: line2 } as Fact], { coach: "mila", board: (ply) => ([5, 9].includes(ply) ? board(ply) : null) });
    expect(v.notes.get(5)!.map((n) => n.term)).toContain("fork");
    expect(v.said.get(5)![0].segments.some((s) => s.term === "fork")).toBe(true);
    expect(v.notes.get(9)?.some((n) => n.term === "fork") ?? false).toBe(false);
    expect(v.said.get(9)![0].segments.some((s) => s.term === "fork")).toBe(true);
    for (const notes of v.notes.values()) expect(notes.length).toBeLessThanOrEqual(NOTES_PER_MOVE);
  });

  it("keeps the plain voice when your side is unknown, and Burl explains no terms", () => {
    const v = voiceGame(3, null, [blunder(5)], () => [cheap], { coach: "mila" });
    expect(text(v.said.get(5)![0].segments)).toBe("Black's pawn can now take White's knight.");
    expect(v.notes.size).toBe(0);
    const burl = voiceGame(3, "white", [blunder(5)], () => [cheap]);
    expect(burl.coach).toBe("burl");
    expect(burl.notes.size).toBe(0);
  });
});

describe("the closing line", () => {
  const base: GameNumbers = { blunders: 0, mistakes: 1, misses: 0, theirBlunders: 0, accuracy: 80, result: "win" };
  const c = en.coaches.burl.closing;
  const pick = (lines: readonly string[], game: number, key: string) => lines[hash(`${game}:closing:${key}`) % lines.length];

  it("picks the line that fits your numbers", () => {
    expect(closingLine(1, { ...base, blunders: 3 })).toBe(fmt(pick(c.blunders, 1, "blunders"), { n: 3 }));
    expect(closingLine(1, { ...base, mistakes: 0 })).toBe(pick(c.clean, 1, "clean"));
    expect(closingLine(1, { ...base, mistakes: 0, accuracy: 93.27 })).toBe(fmt(pick(c.accuracy, 1, "accuracy"), { accuracy: "93.3" }));
    expect(closingLine(1, { ...base, blunders: 1, theirBlunders: 2 })).toBe(fmt(pick(c.theirBlunders, 1, "theirBlunders"), { n: 2 }));
    expect(closingLine(1, { ...base, result: "loss", theirBlunders: 2 })).toBe(pick(c.loss, 1, "loss"));
    expect(closingLine(1, { ...base, result: "draw" })).toBe(pick(c.draw, 1, "draw"));
    expect(closingLine(1, base)).toBe(pick(c.win, 1, "win"));
    expect(closingLine(1, null)).toBeNull();
    expect(closingLine(1, { ...base, blunders: 3 }, "mila")).toBe(fmt(en.coaches.mila.closing.blunders[0], { n: 3 }));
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
