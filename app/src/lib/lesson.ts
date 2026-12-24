// Opening lessons: one sentence on why a move of a main line is played, from the facts the core
// finds (`luft_core::explain::idea`), in the chosen voice: the standard tone, Burl or Mila.
// A move without a specific fact gets no sentence.

import type { PieceAt } from "./ipc";
import { fmt, m } from "./i18n";

/** One fact about a move (see `Idea` in the core). */
export type Idea =
  | { kind: "gambit"; piece: PieceAt }
  | { kind: "leavesEnPrise"; target: PieceAt }
  | { kind: "givesCheck" }
  | { kind: "attacksDefender"; target: PieceAt; defended: PieceAt }
  | { kind: "blocksCheck" }
  | { kind: "stepsBackEarly"; threats: string[]; aims: string | null }
  | { kind: "supportsBreak"; push: string; wing: "kingside" | "queenside" }
  | { kind: "closesCentre"; mine: "kingside" | "queenside"; theirs: "kingside" | "queenside" }
  | { kind: "fianchetto"; square: string }
  | { kind: "preparesFianchetto"; square: string }
  | { kind: "castles"; long: boolean; again: boolean }
  | { kind: "pins"; piece: PieceAt; to: string }
  | { kind: "takesBack"; piece: string }
  | { kind: "takes"; piece: PieceAt }
  | { kind: "offersTrade"; piece: string }
  | { kind: "retreats"; piece: PieceAt }
  | { kind: "attacksPiece"; target: PieceAt }
  | { kind: "aimsAt"; square: string; again: boolean }
  | { kind: "outBefore"; pawnMove: string }
  | { kind: "preparesPushAgainst"; push: string; target: PieceAt }
  | { kind: "makesRoom"; square: string; piece: string }
  | { kind: "keepsOff"; square: string; pieces: string[] }
  | { kind: "keepsKnightOut"; square: string; knight: PieceAt }
  | { kind: "defends"; target: PieceAt }
  | { kind: "attacksPawn"; target: PieceAt }
  | { kind: "challenges"; target: PieceAt }
  | { kind: "broadCentre" }
  | { kind: "takesCentre"; square: string }
  | { kind: "prepares"; push: string }
  | { kind: "covers"; square: string }
  | { kind: "opensLine"; bishop: PieceAt }
  | { kind: "supports"; target: PieceAt }
  | { kind: "clearsCastling"; long: boolean };

export type Doubt = "pin" | "sacrifice" | "kingMove" | "check" | "capture";

/** What a lesson says about one move (`MoveIdea` in the core). */
export interface MoveIdea {
  ply: number;
  san: string;
  color: "white" | "black";
  develops: string | null;
  main: Idea | null;
  second: Idea | null;
  arrow: [string, string] | null;
  doubts: Doubt[];
  uci: string;
  /** The sentence is written by hand (`lessons.fixed`): its key. */
  fixed: FixedId | null;
}

/** The keys of the sentences written by hand. */
export type FixedId = keyof typeof m.lessons.fixed;

export type LessonVoice = "standard" | "burl" | "mila";

/** A part of the sentence: text, or a term Mila explains (`term`, the text all the same). */
export type LessonSegment = { text: string; term?: TermId };

export type TermId = keyof typeof m.lessons.mila.terms;

const pieceName = (p: string) => m.explain.pieces[p as keyof typeof m.explain.pieces] ?? p;
const named = (p: PieceAt) => fmt(m.explain.the, { piece: fmt(m.explain.pieceOn, { piece: pieceName(p.piece), square: p.square }) });

const CENTRE = ["d4", "e4", "d5", "e5"];

/** A fact's placeholders; `color`: the side that moves; `mine` (Mila, Burl): whether it is the
 *  learner's move, so the sides read "you" and "your opponent". */
function values(idea: Idea, color: "white" | "black", mine: boolean | null = null): Record<string, string> {
  const wing = (long: boolean) => (long ? m.lessons.wing.long : m.lessons.wing.short);
  switch (idea.kind) {
    case "gambit":
      return { target: fmt(m.explain.pieceOn, { piece: pieceName(idea.piece.piece), square: idea.piece.square }) };
    case "castles":
      return { wing: wing(idea.long) };
    case "clearsCastling":
      return { wing: wing(idea.long) };
    case "pins":
      return { target: named(idea.piece), to: pieceName(idea.to) };
    case "takesBack":
    case "offersTrade":
      return { piece: pieceName(idea.piece) };
    case "takes":
      return { target: named(idea.piece) };
    case "retreats":
      return { square: idea.piece.square, piece: pieceName(idea.piece.piece) };
    case "attacksPiece":
    case "defends":
    case "attacksPawn":
    case "challenges":
    case "supports":
      return { target: named(idea.target) };
    case "aimsAt":
    case "covers":
    case "takesCentre":
      return { square: idea.square };
    case "outBefore":
      return { push: idea.pawnMove };
    case "preparesPushAgainst":
      return { push: idea.push, target: named(idea.target) };
    case "prepares":
      return { push: idea.push };
    case "makesRoom":
      return { square: idea.square, piece: pieceName(idea.piece) };
    case "keepsOff":
      return { square: idea.square, pieces: idea.pieces.map(pieceName).reduce((a, b) => fmt(m.explain.andList, { a, b })) };
    case "keepsKnightOut":
      return { square: idea.square, knight: named(idea.knight) };
    case "opensLine":
      return { bishop: named(idea.bishop) };
    case "broadCentre":
    case "blocksCheck":
    case "givesCheck":
      return {};
    case "attacksDefender":
      return { target: named(idea.target), defended: named(idea.defended) };
    case "leavesEnPrise":
      return { target: named(idea.target) };
    case "stepsBackEarly":
      // "d4", "…Na5 or …d5", "…Na5, …b5 or …d5"
      return { threats: idea.threats.length < 2 ? (idea.threats[0] ?? "") : fmt(m.lessons.or, { a: idea.threats.slice(0, -1).join(", "), b: idea.threats.at(-1)! }), aims: idea.aims ?? "" };
    case "supportsBreak":
      return { push: idea.push, wing: m.lessons.wings[idea.wing] };
    case "closesCentre": {
      const other = color === "white" ? "black" : "white";
      const side = (c: "white" | "black") => (mine === null ? m.lessons.sides[c] : (c === color) === mine ? m.lessons.persons.you : m.lessons.persons.opponent);
      return { mine: m.lessons.wings[idea.mine], theirs: m.lessons.wings[idea.theirs], mySide: side(color), theirSide: side(other) };
    }
    case "fianchetto":
    case "preparesFianchetto":
      return { square: idea.square };
  }
}

/** The key of a fact's template: castling again, aiming again, a bishop that keeps aiming and a
 *  challenge in the centre have their own. */
function key(idea: Idea): string {
  if (idea.kind === "castles" && idea.again) return "castlesAgain";
  if (idea.kind === "aimsAt" && idea.again) return "aimsAtAgain";
  if (idea.kind === "stepsBackEarly" && idea.aims) return "stepsBackEarlyAiming";
  if (idea.kind === "challenges" && CENTRE.includes(idea.target.square)) return "challengesCentre";
  return idea.kind;
}

interface VoiceTemplates {
  developsAlone: string;
  develops: string;
  alone: Record<string, string>;
  clause: Record<string, string>;
}

function templates(voice: LessonVoice, mine: boolean): VoiceTemplates {
  if (voice === "standard") return m.lessons.standard;
  const v = m.lessons[voice];
  return { ...v[mine ? "you" : "them"], clause: v.clause };
}

/** The sentence for a move (null when there is none): `mine` for the side the lesson teaches. */
export function lessonText(idea: MoveIdea, voice: LessonVoice, mine: boolean): string | null {
  if (idea.fixed) return m.lessons.fixed[idea.fixed][voice];
  const t = templates(voice, mine);
  const main = idea.main;
  const piece = idea.develops ? pieceName(idea.develops) : null;
  if (!main) return piece ? fmt(t.developsAlone, { piece }) : null;
  const clause = (x: Idea) => {
    const c = t.clause[key(x)] ?? (key(x) === "challengesCentre" ? t.clause.challenges : undefined);
    return c ? fmt(c, values(x, idea.color, voice === "mila" ? mine : null)) : null;
  };
  if (piece) {
    const c = clause(main);
    if (c) return fmt(t.develops, { piece, clause: c });
  }
  const template = t.alone[key(main)];
  const alone = fmt(template, values(main, idea.color));
  // A second fact is never dropped where it can be said: it joins the first
  // sentence of the line, after "and" where the move or the piece is the subject ("Steps out of
  // the attack to g3 and attacks the bishop on f5."), after ", and it" where a person is ("You
  // take the knight on c6, and it attacks the queen on d8."). A remark after the first sentence
  // stays behind it.
  const second = idea.second ? clause(idea.second) : null;
  if (!second) return alone;
  const first = firstSentence(template);
  const how = joinable(first, voice);
  if (!how) return alone;
  const said = fmt(first, values(main, idea.color)).slice(0, -1);
  // The rest of the line stays (Burl's remark after his sentence).
  const rest = fmt(template.slice(first.length), values(main, idea.color));
  return (how === "and" ? `${said} and ${second}.` : `${said}, and it ${second}.`) + rest;
}

/** A template's first sentence (the whole template when it has one). */
function firstSentence(template: string): string {
  const end = template.search(/[.!?] /);
  return end < 0 ? template : template.slice(0, end + 1);
}

/** How a second fact joins a one-sentence template: "and" when the move or the moved piece is
 *  its subject, "it" (", and it …") when a person is; null after a colon or a comma. */
function joinable(template: string, voice: LessonVoice): "and" | "it" | null {
  if (!template.endsWith(".") || /[:,]/.test(template.slice(0, -1))) return null;
  if (voice === "standard" || /^(This|That|Your \{piece\}|Their \{piece\}|The \{piece\}|Your bishop|Their bishop|The bishop) /.test(template)) return "and";
  if (/^(You|Your opponent) /.test(template)) return "it";
  return null;
}

/** Where Mila's terms are in her sentence. */
const TERMS: Record<TermId, RegExp> = {
  centre: /\bcenter\b/i,
  develop: /\bdevelops?\b/i,
  castle: /\bcastl(?:e|es|ing)\b/i,
  pin: /\bpins?\b/i,
  gambit: /\bgambit\b/i,
  fianchetto: /\bfianchetto\b/i,
  trade: /\btrade\b/i,
};

/** The sentence as segments with Mila's terms marked, and the terms explained at this move (each
 *  once a lesson, at most two a move); `explained` carries what the lesson already explained. */
export function lessonSegments(text: string, voice: LessonVoice, explained: Set<TermId>): { segments: LessonSegment[]; notes: TermId[] } {
  if (voice !== "mila") return { segments: [{ text }], notes: [] };
  const hits = (Object.entries(TERMS) as [TermId, RegExp][])
    .map(([term, re]) => ({ term, m: re.exec(text) }))
    .filter((x): x is { term: TermId; m: RegExpExecArray } => x.m !== null)
    .sort((a, b) => a.m.index - b.m.index);
  const segments: LessonSegment[] = [];
  const notes: TermId[] = [];
  let last = 0;
  for (const { term, m: hit } of hits) {
    if (hit.index < last) continue;
    if (hit.index > last) segments.push({ text: text.slice(last, hit.index) });
    segments.push({ text: hit[0], term });
    last = hit.index + hit[0].length;
    if (!explained.has(term) && notes.length < 2) {
      explained.add(term);
      notes.push(term);
    }
  }
  if (last < text.length) segments.push({ text: text.slice(last) });
  return { segments, notes };
}
