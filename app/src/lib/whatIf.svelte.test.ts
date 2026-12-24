import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Chess } from "chessops/chess";
import { makeSan, parseSan } from "chessops/san";
import { makeUci, parseUci } from "chessops/util";
import { lessonText } from "./lesson";
import { sayAll } from "./lessonRun.svelte";
import { MOCK_LESSONS } from "./mockLesson";
import { en } from "./i18n/en";
import type { Deviation, Lead } from "./ipc";
import { numbered, sansOf } from "./openings.svelte";
import library from "../../../crates/core/data/openings/library.json";
import tsv from "../../../crates/core/data/openings/lesson-deviations.tsv?raw";
import { carefulAt, judge, leadText, lineOf, whatIf, words } from "./whatIf.svelte";

const lesson = MOCK_LESSONS.italian;
const d = lesson.deviations[0];
const play = (uci: string) => whatIf.play(uci.slice(0, 2), uci.slice(2, 4));

beforeEach(() => {
  vi.useFakeTimers();
  whatIf.close();
  whatIf.open(lesson);
});
afterEach(() => vi.useRealTimers());

/** Starts entry `i` and lets their move happen. */
function ask(i = 0) {
  whatIf.start(i);
  vi.runAllTimers();
}

describe("What if …?", () => {
  it("shows their move, then asks for yours", () => {
    whatIf.start(0);
    expect(whatIf.phase).toBe("auto");
    expect(whatIf.dests().size).toBe(0);
    vi.runAllTimers();
    expect(whatIf.phase).toBe("ask");
    expect(whatIf.board().last).toEqual(["g8", "f6"]);
    expect(whatIf.dests().get("d2")).toContain("d3");
  });

  it("takes the explained answer and goes through the moves after it", () => {
    ask();
    play(d.answer);
    expect(whatIf.phase).toBe("answered");
    expect(whatIf.verdict).toMatchObject({ kind: "right", san: "4.d3" });
    expect(whatIf.done).toEqual([d.id]);
    whatIf.goTo(99);
    expect(whatIf.ply).toBe(lineOf(d).length);
    whatIf.goTo(0);
    expect(whatIf.ply).toBe(d.before.length);
  });

  it("counts every good answer as right, in every entry", () => {
    lesson.deviations.forEach((x, i) => {
      for (const good of x.good) {
        ask(i);
        play(good);
        expect(whatIf.verdict?.kind, good).toBe("alsoRight");
        vi.runAllTimers();
        expect(whatIf.phase).toBe("answered");
        // The board goes on with the explained answer.
        expect(whatIf.board().last?.join("")).toBe(x.answer);
      }
      ask(i);
      play(x.answer);
      expect(whatIf.verdict?.kind).toBe("right");
    });
    expect(whatIf.done).toHaveLength(lesson.deviations.length);
    expect(whatIf.nextOpen()).toBeNull();
  });

  it("a playable move is no mistake: no arrow, however often", () => {
    ask();
    for (let k = 0; k < 3; k++) {
      play(d.playable[0]);
      expect(whatIf.verdict?.kind).toBe("playable");
      vi.runAllTimers();
    }
    expect(whatIf.arrow).toBeNull();
    expect(whatIf.phase).toBe("ask");
  });

  it("takes a wrong move back, shows the answer at the second and says why the lesson's move is bad", () => {
    ask();
    play(d.avoid[0]);
    expect(whatIf.verdict).toMatchObject({ kind: "avoid", san: "4.c3" });
    expect(whatIf.arrow).toBeNull();
    vi.runAllTimers();
    expect(whatIf.board().last).toEqual(["g8", "f6"]);
    play("h2h4");
    expect(whatIf.verdict?.kind).toBe("wrongShow");
    expect(whatIf.arrow).toEqual(["d2", "d3"]);
    vi.runAllTimers();
    play(d.answer);
    expect(whatIf.verdict?.kind).toBe("shown");
  });

  it("hints first the piece, then the move", () => {
    ask();
    whatIf.hint();
    expect([whatIf.hintSquare, whatIf.arrow]).toEqual(["d2", null]);
    whatIf.hint();
    expect(whatIf.arrow).toEqual(["d2", "d3"]);
  });

  it("leaving an entry while their move is coming stops it", () => {
    whatIf.start(0);
    whatIf.toList();
    vi.runAllTimers();
    expect(whatIf.phase).toBe("list");
  });

  it("goes on with the most frequent one still open; another lesson starts anew", () => {
    ask(1);
    play(lesson.deviations[1].answer);
    expect(whatIf.nextOpen()).toBe(0);
    whatIf.open(MOCK_LESSONS["kings-indian"]);
    expect(whatIf.done).toEqual([]);
  });
});

describe("the lesson's own move after a frequent other move", () => {
  it("gets a note where it is bad, and nowhere else", () => {
    const at = lesson.uci.map((_, i) => carefulAt(lesson, i + 1).map((x) => x.id));
    expect(at[4]).toEqual(["italian-nf6-early"]); // 3.Bc4
    expect(at[6]).toEqual(["italian-nf6"]); // 4.c3
    expect(at.flat()).toHaveLength(2);
    for (const x of lesson.deviations) for (const u of x.avoid) expect(judge(x, u)).toBe("avoid");
  });
});

/** Plays every numbered move of a text ("4…exd4 5.Nxd4"): from the numbered move before it, or
 *  else from the entry's line; a move right behind one goes on from it ("3.dxc5 dxc5"). Returns the
 *  moves that are not legal there. */
function illegal(text: string, line: string[]): string[] {
  const bad: string[] = [];
  let at = { pos: Chess.default(), ply: -1 };
  let end = -1;
  for (const found of text.matchAll(/(\d+)(\.|…)([A-Za-z][A-Za-z0-9+#=-]*)|(?:[KQRBN][a-h]?[1-8]?x?|[a-h]x)?[a-h][1-8][+#]?|O-O(?:-O)?/g)) {
    const [all, no, dots, numberedSan] = found;
    const next = !no && at.ply >= 0 && found.index === end + 1 && text[end] === " ";
    if (!no && !next) continue;
    end = found.index + all.length;
    const san = numberedSan ?? all;
    const ply = no ? (Number(no) - 1) * 2 + (dots === "…" ? 1 : 0) : at.ply;
    const from = (moves: string[]) => {
      const pos = Chess.default();
      for (const u of moves) pos.play(parseUci(u)!);
      return pos;
    };
    let pos = at.ply === ply ? at.pos : null;
    if (!pos && ply <= line.length) pos = from(line.slice(0, ply));
    const mv = pos ? parseSan(pos, san) : undefined;
    if (!pos || !mv || makeSan(pos, mv) !== san) {
      bad.push(all);
      at = { pos: Chess.default(), ply: -1 };
      continue;
    }
    pos.play(mv);
    at = { pos, ply: ply + 1 };
  }
  return bad;
}

/** Every entry of every lesson, read from the data the app is built with. */
const ALL: (Deviation & { lesson: string })[] = tsv
  .split("\n")
  .filter((l) => l && !l.startsWith("#"))
  .map((l) => {
    const [id, own, before, their, answer, good, playable, avoid, more, share, into, ownMoves] = l.split("\t");
    const pos = Chess.default();
    const play = (list: string, on = pos) =>
      list.split(" ").filter((x) => x !== "-").map((san) => {
        const mv = parseSan(on, san)!;
        on.play(mv);
        return makeUci(mv);
      });
    const each = (list: string) => list.split(" ").filter((x) => x !== "-").map((san) => play(san, pos.clone())[0]);
    const start = play(before);
    const [theirs] = play(their);
    const belongs = each(ownMoves);
    const lists = { good: each(good), playable: each(playable), avoid: each(avoid) };
    const leads: Lead[] = into.split("; ").filter((x) => x !== "-").map((x) => {
      const [moves, to] = x.split("=");
      const [by, ...then] = play(moves, pos.clone());
      const [other, weaker] = to.split(" ");
      return { by, then, name: other === own ? null : library.openings.find((o) => o.id === other)!.name, weaker: weaker === "weaker" };
    });
    return { lesson: own, id: id as Deviation["id"], before: start, their: theirs, ...lists, answer: play(answer)[0], more: play(more), share: Number(share), leads, own: belongs };
  });

/** With castling as the app writes it. */
const castled = (x: Deviation): Deviation => JSON.parse(JSON.stringify(x).replace(/e1h1/g, "e1g1").replace(/e8h8/g, "e8g8"));

describe("a move into another lesson", () => {
  const of = (id: string) => ALL.find((x) => x.id === id)!;

  it("is right and named, with the moves up to there", () => {
    const x = of("kings-indian-nc3");
    expect(judge(x, "g7g6")).toBe("alsoRight");
    expect(leadText(x, "g7g6")).toBe("after 3.e4 d6 you are in the Pirc Defense");
    expect(leadText(x, x.answer)).toBe("");
    whatIf.open({ ...MOCK_LESSONS["kings-indian"], deviations: [x] });
    ask();
    play("g7g6");
    expect(whatIf.said()).toBe("2…g6 is right too: after 3.e4 d6 you are in the Pirc Defense. 2…d5 is stronger.");
  });

  it("says it for the explained answer as well", () => {
    const x = of("alekhine-nc3");
    whatIf.open({ ...MOCK_LESSONS["kings-indian"], deviations: [x] });
    ask();
    play(x.answer);
    expect(whatIf.said()).toBe("2…e5 is right. You are in the Vienna Game now.");
  });

  it("is never wrong, in any entry", () => {
    for (const x of ALL) for (const l of x.leads) expect(["right", "alsoRight"], x.id).toContain(judge(x, l.by));
  });
});

describe("a move of the opening itself", () => {
  it("is right and says so, never a mistake", () => {
    expect(ALL.some((x) => x.own.length)).toBe(true);
    for (const x of ALL.map(castled)) {
      for (const u of x.own) {
        expect(judge(x, u), x.id).toBe("alsoRight");
        expect(leadText(x, u), x.id).toBe("");
        whatIf.open({ ...MOCK_LESSONS.italian, side: x.before.length % 2 ? "white" : "black", deviations: [x] });
        ask();
        play(u);
        expect(whatIf.said(), x.id).toMatch(/ is right too: it belongs to this opening\. .* is stronger\.$/);
      }
    }
  });
});

describe("a move of the opening that gives too much away", () => {
  // Leaves a free pawn or more on the board: playable with the reason, or a warning when it leaves
  // you clearly worse.
  const PLAYABLE: Record<string, string[]> = {
    "blackmar-diemer-nf6": ["Nc3", "f3"], "danish-d5": ["Nc3"], "danish-nf6": ["Nc3", "Bc4"], "center-game-d5": ["Nc3"],
    "london-e5": ["c3", "e3"], "colle-e5": ["c3", "e3"], "kia-e5": ["d3"], "scandinavian-nf3-early": ["Nf6", "c6", "e6"], "alekhine-bc4": ["e6"],
  };
  const AVOID: Record<string, string[]> = { "latvian-bc4": ["f5", "Qf6"], "latvian-d4": ["Qf6"], "albin-e3": ["Qd7"] };
  const say = (id: string, san: string) => {
    const x = castled(ALL.find((y) => y.id === id)!);
    const uci = [...x.playable, ...x.avoid].find((u) => sansOf([...x.before, x.their, u]).at(-1) === san);
    expect(uci, `${id} ${san}`).toBeDefined();
    whatIf.open({ ...MOCK_LESSONS.italian, side: x.before.length % 2 ? "white" : "black", deviations: [x] });
    ask();
    play(uci!);
    return whatIf.said();
  };

  it("is playable, with what is stronger there", () => {
    for (const [id, sans] of Object.entries(PLAYABLE)) for (const s of sans) expect(say(id, s), id).toMatch(/ is playable, but there is something stronger\. (The|Nothing|Your) .+\.$/);
    expect(say("london-e5", "c3")).toBe("2.c3 is playable, but there is something stronger. The pawn on e5 is free: nothing defends it.");
  });

  it("gets its warning when it leaves you clearly worse", () => {
    for (const [id, sans] of Object.entries(AVOID)) for (const s of sans) expect(say(id, s), id).toMatch(/^Not 2…|^Not 3…/);
    expect(say("latvian-bc4", "f5")).not.toBe(say("latvian-bc4", "Qf6"));
  });
});

describe("the words", () => {
  it("are checked for the same entries the lessons have", () => {
    for (const x of lesson.deviations) expect(castled(ALL.find((y) => y.id === x.id)!)).toEqual({ ...x, lesson: "italian" });
  });

  it("name only moves that are legal where they are said", () => {
    for (const x of ALL) {
      const w = words(x.id);
      const line = lineOf(x);
      const san = (u: string) => sansOf([...x.before, x.their, u]).at(-1)!;
      const why = Object.entries(w.why ?? {});
      const [first] = x.avoid.filter((u) => !w.why?.[san(u)]);
      const avoid = first ? numbered(x.before.length + 1, san(first)) : "";
      const texts = [w.standard, w.burl, w.mila, w.also, w.careful?.replace(/ instead of \S+(?=,)/, ""), w.avoid?.replace("{san}", avoid), ...why.map(([s, t]) => t.replace("{san}", numbered(x.before.length + 1, s)))];
      for (const t of texts) if (t) expect(illegal(t, line), t).toEqual([]);
      // Bad there: the lesson's own move has both the note and the answer to trying it.
      expect(!!w.avoid, x.id).toBe(!!first);
      expect(x.avoid.filter((u) => !w.why?.[san(u)]).length, x.id).toBeLessThanOrEqual(1);
      // A reason belongs to a move to avoid ("Not …") or to a playable one.
      for (const [s, t] of why) expect((t.startsWith("Not {san}") ? x.avoid : x.playable).map(san), x.id).toContain(s);
      if (w.careful) expect(x.avoid.length, x.id).toBeGreaterThan(0);
      // One note is enough where several of their moves make the same move bad.
      if (first) expect(ALL.some((y) => y.lesson === x.lesson && y.avoid.includes(first) && y.before.length === x.before.length && words(y.id).careful), x.id).toBe(true);
    }
    expect(illegal("After 3…d6 go back with 4.Ng3.", lineOf(lesson.deviations[2]))).toEqual(["4.Ng3"]);
    expect(illegal("After 3…d6 4.Nf3 Nxe5 it goes on.", lineOf(lesson.deviations[2]))).toEqual(["Nxe5"]);
  });

  it("are short and there for every entry", () => {
    expect(Object.keys(en.openings.lesson.whatIf.says).sort()).toEqual(ALL.map((x) => x.id).sort());
    for (const w of Object.values(en.openings.lesson.whatIf.says)) for (const t of [w.standard, w.burl, w.mila]) expect(t.match(/[.!?](?= |$)/g)!.length, t).toBeLessThanOrEqual(3);
  });
});

describe("sentences written by hand", () => {
  it("are said in every voice instead of a rule's, and the standard one works as a hint", () => {
    const base = { ...lesson.ideas[2], develops: null, main: null, second: null };
    for (const [key, texts] of Object.entries(en.lessons.fixed)) {
      const idea = { ...base, fixed: key as keyof typeof en.lessons.fixed };
      for (const v of ["standard", "burl", "mila"] as const) expect(lessonText(idea, v, true)).toBe(texts[v]);
      expect(texts.standard).toMatch(/^[A-Z][a-z]+s\b/);
    }
    expect(Object.keys(en.lessons.fixed)).toHaveLength(17);
    const own = { ...lesson, ideas: lesson.ideas.map((x, i) => (i === 0 ? { ...x, fixed: "danish-c3" as const } : x)) };
    const said = sayAll(own, "mila")[0];
    expect(said.text).toBe(en.lessons.fixed["danish-c3"].mila);
    expect(said.notes).toContain("gambit");
  });
});
