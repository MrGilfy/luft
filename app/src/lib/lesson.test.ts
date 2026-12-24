import { describe, expect, it } from "vitest";
import { lessonSegments, lessonText, type MoveIdea, type TermId } from "./lesson";
import { en } from "./i18n/en";
import { fmt } from "./i18n";
import { sayAll } from "./lessonRun.svelte";
import { MOCK_LESSONS } from "./mockLesson";

const p = (piece: string, square: string, color: "white" | "black" = "black") => ({ piece: piece as "pawn", square, color });
const move = (over: Partial<MoveIdea>): MoveIdea => ({ ply: 3, san: "Nf3", uci: "g1f3", fixed: null, color: "white", develops: null, main: null, second: null, arrow: null, doubts: [], ...over });

describe("lesson sentences", () => {
  it("say a knight brought out together with what it does, in each voice", () => {
    const m = move({ develops: "knight", main: { kind: "attacksPawn", target: p("pawn", "e5") } });
    expect(lessonText(m, "standard", true)).toBe("Develops the knight and attacks the pawn on e5.");
    expect(lessonText(m, "mila", true)).toBe("You develop the knight, and it attacks the pawn on e5.");
    expect(lessonText(m, "mila", false)).toBe("Your opponent develops the knight, and it attacks the pawn on e5.");
    expect(lessonText(m, "burl", true)).toBe("Out comes the knight, and it attacks the pawn on e5.");
  });

  it("give no sentence where nothing specific is found", () => {
    expect(lessonText(move({}), "standard", true)).toBeNull();
    expect(lessonText(move({ develops: "bishop" }), "standard", true)).toBe("Develops the bishop.");
  });

  it("join a second fact only where the sentence's subject is the move or the piece", () => {
    const retreat = move({ main: { kind: "retreats", piece: p("knight", "g3", "white") }, second: { kind: "attacksPiece", target: p("bishop", "f5") } });
    expect(lessonText(retreat, "standard", false)).toBe("Steps out of the attack to g3 and attacks the bishop on f5.");
    expect(lessonText(retreat, "mila", false)).toBe("Their knight steps out of the attack to g3 and attacks the bishop on f5.");
    const centre = move({ main: { kind: "broadCentre" }, second: { kind: "opensLine", bishop: p("bishop", "c1", "white") } });
    expect(lessonText(centre, "mila", false)).toBe("This puts two of their pawns side by side in the center and opens a way out for the bishop on c1.");
    // Burl's remark stays behind the joined sentence.
    expect(lessonText(centre, "burl", true)).toBe("That puts two pawns side by side in the center and opens the line for the bishop on c1. Lovely.");
    // A person as the subject: ", and it".
    const takes = move({ main: { kind: "takes", piece: p("knight", "c6") }, second: { kind: "attacksPiece", target: p("queen", "d8") } });
    expect(lessonText(takes, "mila", true)).toBe("You take the knight on c6, and it attacks the queen on d8.");
    expect(lessonText(takes, "standard", true)).toBe("Takes the knight on c6 and attacks the queen on d8.");
  });

  it("tell the learner which wing is theirs once the center is closed (Mila)", () => {
    const d5 = move({ color: "white", main: { kind: "attacksPiece", target: p("knight", "c6") }, second: { kind: "closesCentre", mine: "queenside", theirs: "kingside" } });
    expect(lessonText(d5, "mila", false)).toBe("This attacks the knight on c6 and closes the center, so the play moves to the wings: the kingside for you, the queenside for your opponent.");
    expect(lessonText(d5, "standard", false)).toBe("Attacks the knight on c6 and closes the center: now Black plays on the kingside, White on the queenside.");
  });

  it("say \"in the center\" only for d4, d5, e4 and e5", () => {
    const flank = move({ main: { kind: "challenges", target: p("pawn", "b5", "white") } });
    expect(lessonText(flank, "mila", false)).toBe("This attacks the pawn on b5.");
    const centre = move({ main: { kind: "challenges", target: p("pawn", "d5") } });
    expect(lessonText(centre, "mila", true)).toBe("This attacks the pawn on d5 in the center.");
  });

  it("say castling as well only when the template asks for it, and a blocked check", () => {
    expect(lessonText(move({ main: { kind: "castles", long: false, again: true } }), "standard", false)).toBe("Castles short as well.");
    expect(lessonText(move({ develops: "bishop", main: { kind: "blocksCheck" } }), "standard", true)).toBe("Develops the bishop and blocks the check.");
  });

  it("mark Mila's terms and explain each once a lesson, at most two a move", () => {
    const explained = new Set<TermId>();
    const first = lessonSegments("You develop the knight, and it attacks the pawn on e5 in the center.", "mila", explained);
    expect(first.notes).toEqual(["develop", "centre"]);
    expect(first.segments.filter((s) => s.term).map((s) => s.text)).toEqual(["develop", "center"]);
    expect(lessonSegments("This puts a pawn in the center.", "mila", explained).notes).toEqual([]);
    expect(lessonSegments("Develops the knight.", "standard", new Set()).notes).toEqual([]);
  });

  it("have every template for every fact in every voice", () => {
    const kinds = Object.keys(en.lessons.standard.alone);
    for (const v of [en.lessons.mila.you, en.lessons.mila.them, en.lessons.burl.you, en.lessons.burl.them]) expect(Object.keys(v.alone).sort()).toEqual([...kinds].sort());
    for (const c of [en.lessons.mila.clause, en.lessons.burl.clause]) expect(Object.keys(c).sort()).toEqual(Object.keys(en.lessons.standard.clause).sort());
    for (const l of [...Object.values(en.lessons.mila.you.alone), ...Object.values(en.lessons.mila.them.alone)]) expect(l, l).not.toContain("!");
  });
});

describe("a whole lesson", () => {
  it("says each of Mila's terms once, gives moves without a fact no sentence and keeps the moves' order", () => {
    const lesson = MOCK_LESSONS["kings-indian"];
    const said = sayAll(lesson, "mila");
    expect(said.map((s) => s.idea.uci)).toEqual(lesson.uci);
    const notes = said.flatMap((s) => s.notes);
    expect(new Set(notes).size).toBe(notes.length);
    expect(notes).toContain("fianchetto");
    for (const s of said) if (!s.idea.fixed && (!s.idea.main && !s.idea.develops)) expect(s.text).toBeNull();
    // 8.d5 tells Black (the learner) that the kingside is theirs.
    expect(said[14].text).toContain("the kingside for you");
  });
});

describe("the hint after a wrong move", () => {
  it("has a heading and a sentence in each voice around the neutral one, which starts with its verb", () => {
    const text = "develops the bishop and aims at f7, which only the king defends.";
    expect(fmt(en.openings.lesson.remember.standard, { text })).toBe("The move here develops the bishop and aims at f7, which only the king defends.");
    expect(fmt(en.openings.lesson.remember.mila, { text })).toBe("The move we're looking for develops the bishop and aims at f7, which only the king defends.");
    expect(fmt(en.openings.lesson.remember.burl, { text })).toBe("The right one develops the bishop and aims at f7, which only the king defends.");
    expect(en.openings.lesson.rememberTitle).toEqual({ standard: "Not this one", mila: "Not quite!", burl: "Wrong move" });
    // Every neutral sentence starts with a verb, so it reads after "The move here".
    for (const l of Object.values(en.lessons.standard.alone)) expect(l, l).toMatch(/^[A-Z][a-z]+s\b/);
  });
});
