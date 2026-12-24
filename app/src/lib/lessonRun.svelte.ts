// An opening lesson on the opening's page: Watch the main line from
// the start position, move by move, with one sentence on why each move is played (in the chosen
// coach's voice), then Try your side's moves (the drill as practice: nothing recorded), then the
// question whether the line goes on your list, and "What if …?": the opponent's most frequent
// other moves (see whatIf.svelte.ts). Only for the library's openings.

import { Chess } from "chessops/chess";
import { makeSan } from "chessops/san";
import { parseUci } from "chessops/util";
import { drill } from "./drill.svelte";
import { ipc, type LearnedLine, type Lesson, type Side } from "./ipc";
import { lessonSegments, lessonText, type LessonSegment, type LessonVoice, type MoveIdea, type TermId } from "./lesson";
import { findLearned, openings, positionAt } from "./openings.svelte";
import { settings } from "./settings.svelte";
import { whatIf } from "./whatIf.svelte";

export type LessonPhase = "watch" | "try" | "end" | "whatIf";

/** What the lesson says at one move: the sentence (none where nothing specific is found), Mila's
 *  terms and the arrow. */
export interface Said {
  idea: MoveIdea;
  san: string;
  text: string | null;
  segments: LessonSegment[];
  notes: TermId[];
}

/** The voice of the lesson: the coach chosen for the review, or the standard tone. */
export function lessonVoice(voice: string | undefined): LessonVoice {
  return voice === "burl" || voice === "mila" ? voice : "standard";
}

/** Every move's words for a lesson, in order: Mila explains each term once, at its first move. */
export function sayAll(lesson: Lesson, voice: LessonVoice): Said[] {
  const explained = new Set<TermId>();
  const pos = Chess.default();
  return lesson.ideas.map((idea) => {
    const move = parseUci(idea.uci);
    const san = move ? makeSan(pos, move) : idea.san;
    if (move) pos.play(move);
    const text = lessonText(idea, voice, idea.color === lesson.side);
    const { segments, notes } = text ? lessonSegments(text, voice, explained) : { segments: [], notes: [] };
    return { idea, san, text, segments, notes };
  });
}

class LessonRun {
  /** The opening taught, while a lesson runs. */
  id = $state<string | null>(null);
  name = $state("");
  lesson = $state.raw<Lesson | null>(null);
  phase = $state<LessonPhase>("watch");
  /** Watch: moves shown so far (0: the start position). */
  ply = $state(0);
  said = $state.raw<Said[]>([]);
  error = $state<string | null>(null);

  active(): boolean {
    return this.lesson !== null;
  }

  side(): Side {
    return this.lesson?.side ?? "white";
  }

  /** Starts the lesson of a library opening (at move `ply` of Watch, for design checks). */
  async start(id: string, name: string, ply = 0) {
    this.error = null;
    try {
      const lesson = await ipc.openingLesson(id);
      if (!lesson) return;
      whatIf.close();
      this.id = id;
      this.name = name;
      this.lesson = lesson;
      this.said = sayAll(lesson, lessonVoice(settings.value.review?.voice));
      this.phase = "watch";
      this.ply = Math.max(0, Math.min(lesson.uci.length, ply));
    } catch (e) {
      this.error = String(e);
    }
  }

  /** The current move's words in Watch (none at the start position). */
  current(): Said | null {
    return this.ply > 0 ? (this.said[this.ply - 1] ?? null) : null;
  }

  board() {
    return positionAt(this.lesson?.uci ?? [], this.ply);
  }

  next() {
    if (this.phase !== "watch" || !this.lesson) return;
    if (this.ply < this.lesson.uci.length) this.ply++;
    else this.toTry();
  }

  back() {
    if (this.phase === "watch" && this.ply > 0) this.ply--;
  }

  goTo(ply: number) {
    if (this.phase === "watch" && this.lesson) this.ply = Math.max(0, Math.min(this.lesson.uci.length, ply));
  }

  /** Try: your side's moves from the start, the lesson's sentences as the hints. */
  toTry() {
    const l = this.lesson;
    if (!l || !this.id) return;
    this.phase = "try";
    const line: LearnedLine = {
      id: -1,
      side: l.side,
      moves: l.uci,
      name: this.name,
      eco: "",
      opening: this.id,
      added_at: 0,
      attempts: 0,
      last_result: null,
      step: 0,
      due_at: null,
      last_at: null,
      opening_name: this.name,
      main: true,
    };
    drill.startPractice(line, {
      // The neutral sentence (it starts with its verb); the drill says it in the lesson's voice.
      sentence: (ply) => {
        const s = this.said[ply];
        return s?.text ? lessonText(s.idea, "standard", s.idea.color === l.side) : null;
      },
      onDone: () => {
        this.phase = "end";
      },
    });
  }

  /** Whether there are frequent other moves of theirs to answer. */
  hasWhatIf(): boolean {
    return !!this.lesson?.deviations.length;
  }

  /** What if …?: the list, or its entry `index`. */
  toWhatIf(index: number | null = null) {
    const l = this.lesson;
    if (!l || !this.hasWhatIf()) return;
    drill.stop();
    if (this.phase !== "whatIf") whatIf.open(l);
    this.phase = "whatIf";
    if (index !== null) whatIf.start(index);
  }

  /** The line on your list as the lesson's side, if it is. */
  inList(): LearnedLine | undefined {
    const l = this.lesson;
    return l ? findLearned(openings.learned, l.side, l.uci) : undefined;
  }

  /** Watch again from the start. */
  again() {
    drill.stop();
    this.phase = "watch";
    this.ply = 0;
  }

  close() {
    drill.stop();
    whatIf.close();
    this.lesson = null;
    this.id = null;
    this.said = [];
    this.phase = "watch";
    this.ply = 0;
  }
}

export const lessonRun = new LessonRun();
