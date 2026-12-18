// Move explanations: sentences from the facts the backend proves (luft-core `explain`).
// Templates live in the message catalog (`m.explain`); moves in a sentence are segments the
// review turns into buttons that show the line on the board. No sentence starts with a move,
// so the case of a move is never changed.

import { formatScore } from "./board/eval";
import type { Fact, FactLine, Hint, LiveScore, Motif, PieceAt, Trade } from "./ipc";
import { fmt, m } from "./i18n";

/** Part of a sentence: plain text, a move of the fact's line (index into `line.san`), a chess
 *  term a coach explains (`term`, text all the same), or the better move after a mistake, which
 *  shows the review's better line (`better`, a coach's sentence). */
export type Segment = { text: string; term?: string } | { move: number; san: string; key: boolean } | { better: true; san: string };

export interface Sentence {
  segments: Segment[];
  /** The line the sentence's moves belong to (null when it names no move). */
  line: FactLine | null;
  /** A positional remark: shown as less certain. */
  unsure?: boolean;
  /** Said in a coach's voice: one of the coach's templates was used. */
  coach?: boolean;
}

/** A voice for the explanations: picks the template for a key of `m.explain`, the
 *  standard one or a coach's version with the same placeholders, and hears which template was
 *  used in the end (`used` answers whether it was the coach's). Only the tone changes. */
export interface Voicing {
  pick(key: string, standard: string): string;
  used(template: string): boolean;
}

let voicing: Voicing | null = null;
/** Whether the sentence being built used a coach's template. */
let spoke = false;

/** The templates in the current voice: `m.explain`, its top-level templates picked by the
 *  voice. */
function tpl(): typeof m.explain {
  const v = voicing;
  if (!v) return m.explain;
  return new Proxy(m.explain, {
    get(target, key) {
      const value = Reflect.get(target, key);
      return typeof value === "string" && typeof key === "string" ? v.pick(key, value) : value;
    },
  });
}

/** The positional remark's sentence templates in the current voice (keys `positional.<name>`);
 *  its phrases (the hints) stay as they are. */
function positionalTpl(): typeof m.explain.positional {
  const v = voicing;
  const sentence = ["leftWith", "gets", "leftWithAndGets"];
  if (!v) return m.explain.positional;
  return new Proxy(m.explain.positional, {
    get(target, key) {
      const value = Reflect.get(target, key);
      return typeof value === "string" && typeof key === "string" && sentence.includes(key) ? v.pick(`positional.${key}`, value) : value;
    },
  });
}

/** Notes that a template is used in a sentence. */
function use(template: string): string {
  if (voicing?.used(template)) spoke = true;
  return template;
}

/** Squares the board marks for a fact: the piece lost or won, and the piece that does it. */
export interface FactSquares {
  target: string | null;
  by: string | null;
}

/** A placeholder's value: text, a move of the line, or a clause already built. */
type Value = string | { move: number } | Segment[];
type Values = Record<string, Value>;

/** Fills a template into segments (a clause: nothing capitalized); `{move: i}` values become
 *  moves of `line`. */
function fill(template: string, values: Values, line: FactLine | null): Segment[] {
  use(template);
  const out: Segment[] = [];
  let last = 0;
  for (const match of template.matchAll(/\{(\w+)(?:\|([^|{}]*)\|([^|{}]*))?\}/g)) {
    const at = match.index ?? 0;
    if (at > last) out.push({ text: template.slice(last, at) });
    const value = values[match[1]];
    if (value === undefined) out.push({ text: match[0] });
    // `{n|time|times}`: singular or plural by the count (see fmt).
    else if (match[2] !== undefined) out.push({ text: typeof value === "string" && value.trim() === "1" ? match[2] : match[3] });
    else if (typeof value === "string") out.push({ text: value });
    else if (Array.isArray(value)) out.push(...value);
    else if (line && line.san[value.move] !== undefined) out.push({ move: value.move, san: line.san[value.move], key: value.move === line.key });
    else out.push({ text: "…" });
    last = at + match[0].length;
  }
  if (last < template.length) out.push({ text: template.slice(last) });
  return merge(out);
}

/** A whole sentence: the template filled, its first letter capitalized. */
function say(template: string, values: Values, line: FactLine | null): Segment[] {
  return capitalize(fill(template, values, line));
}

/** Joins neighbouring text segments. */
function merge(segments: Segment[]): Segment[] {
  const out: Segment[] = [];
  for (const s of segments) {
    const prev = out.at(-1);
    if ("text" in s && prev && "text" in prev) out[out.length - 1] = { text: prev.text + s.text };
    else out.push(s);
  }
  return out;
}

/** Capitalizes the first letter of a sentence that starts with text (never a move). */
function capitalize(segments: Segment[]): Segment[] {
  const first = segments[0];
  if (!first || !("text" in first) || !first.text) return segments;
  return [{ text: first.text[0].toUpperCase() + first.text.slice(1) }, ...segments.slice(1)];
}

const pieceName = (p: PieceAt) => m.explain.pieces[p.piece];
const named = (p: PieceAt) => fmt(m.explain.pieceOn, { piece: pieceName(p), square: p.square });

/** "knight on c2 and the rook on a1" */
function list(pieces: PieceAt[]): string {
  return pieces.map(named).reduce((a, b) => fmt(m.explain.and, { a, b }));
}

const worth: Record<string, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 100 };
const cheaper = (by: PieceAt, piece: PieceAt) => worth[by.piece] < worth[piece.piece];
const same = (a: PieceAt, b: PieceAt) => a.square === b.square && a.piece === b.piece;

/** Material a fact names: the amount on balance, the trade behind it, the key piece. */
type Material = { amount: number; trade: Trade | null; piece: PieceAt };

/** "a rook", "two pawns", "a knight and a pawn" */
function pieces(list: PieceAt[]): string {
  const t = m.explain.material;
  const counts = new Map<PieceAt["piece"], number>();
  for (const p of [...list].sort((a, b) => worth[b.piece] - worth[a.piece])) counts.set(p.piece, (counts.get(p.piece) ?? 0) + 1);
  const parts = [...counts].map(([piece, n]) => (n === 1 ? fmt(t.a, { piece: m.explain.pieces[piece] }) : fmt(t.two, { pieces: m.explain.piecesPlural[piece] })));
  // "a queen, a knight and a pawn"
  return parts.length > 2 ? fmt(m.explain.andList, { a: parts.slice(0, -1).join(", "), b: parts.at(-1)! }) : parts.reduce((a, b) => fmt(m.explain.andList, { a, b }));
}

/** Material on balance, as the trade along the line: "the rook on a1", "the exchange", "the
 *  queen on e4 for a rook", "the knight on c6 and the pawn on f7"; a plain amount when the
 *  pieces do not add up or are too many. `short`: without squares. */
function material(f: Material, short = false): string {
  const t = m.explain.material;
  const trade = f.trade;
  if (trade && trade.won.length && trade.won.length <= 3 && trade.gave.length <= 2) {
    const won = [...trade.won].sort((a, b) => Number(same(b, f.piece)) - Number(same(a, f.piece)) || worth[b.piece] - worth[a.piece]);
    const gave = trade.gave;
    if (won.length === 1 && gave.length === 1 && won[0].piece === "rook" && worth[gave[0].piece] === 3) return t.exchange;
    // Short: "the knight", "two pawns", "a knight and a pawn"; else every piece with its square,
    // unless there are three or two would read the same (both pawns taken on b5): then short too.
    const names = won.map(named);
    const wonText = short || won.length > 2 || new Set(names).size < names.length
      ? won.length === 1 ? fmt(m.explain.the, { piece: pieceName(won[0]) }) : pieces(won)
      : names.map((n) => fmt(m.explain.the, { piece: n })).reduce((a, b) => fmt(m.explain.andList, { a, b }));
    return gave.length ? fmt(t.forWhat, { won: wonText, gave: pieces(gave) }) : wonText;
  }
  return f.amount === 1 ? t.one : f.amount === 2 ? t.twoPawns : fmt(t.more, { n: f.amount });
}

/** The trade is exactly the key piece. */
const justThePiece = (f: Material) => f.trade?.won.length === 1 && !f.trade.gave.length && same(f.trade.won[0], f.piece);

/** The motif as a clause ("a fork: Nc2+ attacks …"), and whether it names `piece`. The piece
 *  that makes the motif is named by its move when it only gets there in the line. */
function motifClause(motif: Motif, piece: PieceAt, line: FactLine): { segments: Segment[]; names: boolean; same: boolean } {
  const c = motifParts(motif, piece, line);
  // The clause names the key move itself as the move that makes the motif.
  const same = line.motif == null && c.segments.some((s) => "move" in s && s.move === line.key);
  return { ...c, same };
}

function motifParts(motif: Motif, piece: PieceAt, line: FactLine): { segments: Segment[]; names: boolean } {
  const t = tpl();
  const at = line.motif ?? line.key;
  const move: Value = { move: at };
  // The move that makes the motif is the attacker's own (it lands on its square); otherwise the
  // attacker is already there and is named.
  const own = line.uci[at]?.slice(2, 4) === motif.by.square;
  switch (motif.kind) {
    case "fork":
      // Two pieces are attacked: "wins it" would not say which.
      return own
        ? { segments: fill(t.fork, { move, targets: list(motif.targets) }, line), names: false }
        : { segments: fill(t.forkBy, { by: named(motif.by), targets: list(motif.targets) }, line), names: false };
    case "skewer":
      return {
        segments: own
          ? fill(t.skewer, { move, front: pieceName(motif.front), behind: named(motif.behind) }, line)
          : fill(t.skewerBy, { by: named(motif.by), front: pieceName(motif.front), behind: named(motif.behind) }, line),
        names: same(motif.behind, piece),
      };
    case "discoveredAttack":
      return {
        segments: fill(motif.check ? t.discoveredCheck : t.discovered, { move, by: named(motif.by), target: named(motif.target) }, line),
        names: same(motif.target, piece),
      };
    case "pin":
      return line.motif != null && own
        ? { segments: fill(t.pinBy, { move, pinned: named(motif.pinned), behind: pieceName(motif.behind) }, line), names: same(motif.pinned, piece) }
        : { segments: fill(t.pin, { pinned: named(motif.pinned), behind: pieceName(motif.behind), by: named(motif.by) }, line), names: same(motif.pinned, piece) };
    case "removesDefender":
      return {
        segments: fill(motif.lured ? t.deflection : t.removesDefender, { move, defender: named(motif.defender), target: named(motif.target) }, line),
        names: same(motif.target, piece),
      };
    case "threat":
      return { segments: fill(t.threat, { move, threat: motif.threat, targets: list(motif.targets) }, line), names: false };
    case "pinBreaks":
      return {
        segments: fill(t.pinBreaks, { move, by: named(motif.by), pinned: named(motif.pinned), behind: pieceName(motif.behind), target: named(motif.target) }, line),
        names: same(motif.target, piece),
      };
    case "trapped":
      return { segments: fill(t.trapped, { move, piece: named(motif.piece) }, line), names: true };
    case "hanging":
      return { segments: [{ text: named(motif.piece) }], names: true };
  }
}

/** Material won with its motif (a clause, not capitalized): `plain` without one, `withMotif`
 *  / `withMotifIt` with one (the latter when the motif names the piece and the piece is what
 *  is won on balance). */
interface WinTemplates {
  plain: string;
  motif: string;
  /** The motif names the piece, and it is all that is won. */
  it: string;
  /** The motif's move is the capture itself. */
  same: string;
}

function winning(mat: Material, motif: Motif | null, line: FactLine, t: WinTemplates, extra: Values = {}): Segment[] {
  const values = { ...extra, what: material(mat), move: { move: line.key } };
  if (motif && motif.kind !== "hanging") {
    const c = motifClause(motif, mat.piece, line);
    const template = c.same ? t.same : c.names && justThePiece(mat) ? t.it : t.motif;
    return fill(template, { ...values, motif: c.segments }, line);
  }
  return fill(t.plain, values, line);
}

function losesMaterial(f: Extract<Fact, { kind: "losesMaterial" }>): Segment[] {
  const t = tpl();
  const { piece, motif, already, line } = f;
  const values = { piece: named(piece), move: { move: line.key } };
  if (motif?.kind === "hanging") {
    if (cheaper(motif.by, piece)) return say(already ? t.stillTakenByCheaper : t.takenByCheaper, { ...values, by: named(motif.by) }, line);
    return say(already ? t.stillHanging : motif.moved ? t.hangingMoved : t.hanging, values, line);
  }
  return capitalize(winning(f, motif, line, { plain: already ? t.stillLoses : t.loses, motif: t.lossMotif, it: t.lossMotifIt, same: t.lossMotifSame }));
}

function missedMaterial(f: Extract<Fact, { kind: "missedMaterial" }>): Segment[] {
  const t = tpl();
  const { piece, motif, line } = f;
  if (motif?.kind === "hanging") {
    const values = { piece: named(piece), move: { move: line.key } };
    return cheaper(motif.by, piece) ? say(t.missedByCheaper, { ...values, by: named(motif.by) }, line) : say(t.missedFree, values, line);
  }
  return capitalize(winning(f, motif, line, { plain: t.missedWins, motif: t.missedMotif, it: t.missedMotifIt, same: t.missedMotifSame }));
}

/** Pawns from the mover's point of view; a mate counts as a hundred. */
function pawns(s: LiveScore, mover: "white" | "black"): number {
  const v = s.kind === "mate" ? Math.sign(s.value) * 100 : s.value / 100;
  return mover === "white" ? v : -v;
}

/** Which plain sentence fits when no tactic is proven. */
function evalKey(f: Extract<Fact, { kind: "evalSwing" }>, mover: "white" | "black", cls: string): "unpunished" | "winSlips" | "nowLosing" | "advantageGone" | "worse" {
  if (cls === "miss") return "unpunished";
  const best = pawns(f.best, mover);
  const played = pawns(f.played, mover);
  if (best >= 2 && played < 1) return "winSlips";
  if (played <= -2 && best > -1) return "nowLosing";
  if (best >= 0.7 && played < 0.3) return "advantageGone";
  return "worse";
}

function mateSentence(f: Extract<Fact, { kind: "allowsMate" | "missedMate" }>): Sentence {
  const t = tpl();
  const allows = f.kind === "allowsMate";
  if (!f.line) return { segments: say(allows ? t.allowsMateLong : t.missedMateLong, { n: String(f.moves) }, null), line: null };
  const one = f.moves === 1;
  const template = f.back_rank
    ? allows ? (one ? t.allowsBackRank1 : t.allowsBackRank) : one ? t.missedBackRank1 : t.missedBackRank
    : allows ? (one ? t.allowsMate1 : t.allowsMate) : one ? t.missedMate1 : t.missedMate;
  return { segments: say(template, { n: String(f.moves), move: { move: f.line.key } }, f.line), line: f.line };
}

/** Why a good move works, for each fact. `sac`: what the move gives up, if anything; what
 *  follows is then what it gets in return. */
function goodSentence(f: Fact, mover: "white" | "black", sac: Extract<Fact, { kind: "sacrifice" }> | undefined): Sentence | null {
  const t = tpl();
  const sacrificed = sac !== undefined;
  switch (f.kind) {
    case "mates": {
      if (f.moves === 1) return { segments: [{ text: use(t.checkmate) }], line: null };
      if (!f.line) return { segments: say(sacrificed ? t.returnMateLong : t.forcesMateLong, { n: String(f.moves) }, null), line: null };
      const template = f.back_rank ? (sacrificed ? t.returnBackRank : t.forcesBackRank) : sacrificed ? t.returnMate : t.forcesMate;
      return { segments: say(template, { n: String(f.moves), move: { move: f.line.key } }, f.line), line: f.line };
    }
    case "sacrifice":
      return { segments: say(t.sacrifice, { piece: named(f.piece), move: { move: f.line.key } }, f.line), line: f.line };
    case "takesBack":
      return { segments: say(t.takesBack, { piece: named(f.piece) }, null), line: null };
    case "winsMaterial":
      // A hanging piece taken: say so, with the piece; what else the line trades follows.
      if (!sacrificed && !f.back && f.motif?.kind === "hanging" && f.trade?.won.some((w) => same(w, f.piece))) {
        const hanging = say(t.winsHanging, { piece: named(f.piece), move: { move: f.line.key } }, f.line);
        const rest = f.trade.won.filter((w) => !same(w, f.piece));
        if (!rest.length && !f.trade.gave.length) return { segments: hanging, line: f.line };
        if (rest.length) {
          const more: Material = { amount: f.amount - worth[f.piece.piece], trade: { won: rest, gave: f.trade.gave }, piece: rest[0] };
          return { segments: [...hanging, { text: " " }, ...say(t.alsoWins, { what: material(more) }, f.line)], line: f.line };
        }
      }
      return {
        segments: capitalize(
          sacrificed
            ? winning(f, f.motif, f.line, { plain: t.returnWins, motif: t.returnMotif, it: t.returnMotifIt, same: t.returnMotifSame })
            : f.back && !f.motif && f.trade && worth[f.piece.piece] < f.amount
              ? // More than the one capture comes back: say what the whole line wins, not one piece.
                say(t.winsBackTrade, { what: material(f) }, f.line)
              : f.back
              ? winning(f, f.motif, f.line, { plain: t.winsBack, motif: t.winsBackMotif, it: t.winsBackMotif, same: t.winsBackMotifSame }, { piece: named(f.piece) })
              : winning(f, f.motif, f.line, { plain: t.wins, motif: t.winsMotif, it: t.winsMotifIt, same: t.winsMotifSame }),
        ),
        line: f.line,
      };
    case "draws": {
      // The capture of the piece given up ends the game: no need to name it twice.
      if (sac && sac.line.from_ply + sac.line.key === f.line.from_ply + f.line.key) {
        return { segments: [{ text: use(f.how === "stalemate" ? t.returnStalemateAtOnce : t.returnDeadDrawAtOnce) }], line: null };
      }
      const template = f.how === "stalemate" ? (sacrificed ? t.returnStalemate : t.stalemate) : sacrificed ? t.returnDeadDraw : t.deadDraw;
      return { segments: say(template, { move: { move: f.line.key } }, f.line), line: f.line };
    }
    case "promotes":
      return { segments: say(sacrificed ? t.returnPromotes : t.promotes, { pawn: named(f.pawn), move: { move: f.line.key } }, f.line), line: f.line };
    case "onlyMove": {
      const best = pawns(f.best, mover);
      const template = best >= 2 ? t.onlyKeepsWin : best >= 0.7 ? t.onlyKeepsAdvantage : t.onlyHolds;
      return { segments: say(template, { reason: onlyReason(f, mover) }, f.line), line: f.line };
    }
    case "evalSwing":
      return { segments: [{ text: fmt(use(sacrificed ? t.returnNothing : t.goodEval), { score: formatScore(f.played) }) }], line: null };
    default:
      return null;
  }
}

/** What goes wrong after the next best move (move 0 of the line), from the mover's side. */
function onlyReason(f: Extract<Fact, { kind: "onlyMove" }>, mover: "white" | "black"): Segment[] {
  const t = tpl();
  const line = f.line;
  const alt = { move: 0 };
  const r = f.reason;
  switch (r?.kind) {
    case "allowsMate":
      if (!r.line) return fill(t.afterMateLong, { alt, n: String(r.moves) }, line);
      return fill(r.moves === 1 ? t.afterMate1 : t.afterMate, { alt, n: String(r.moves), move: { move: line.key } }, line);
    case "allowsPromotion":
      return fill(t.afterPromotion, { alt, pawn: named(r.pawn), move: { move: line.key } }, line);
    case "losesMaterial":
      return winning(r, r.motif?.kind === "hanging" ? null : r.motif, line, { plain: t.afterLoses, motif: t.afterMotif, it: t.afterMotifIt, same: t.afterMotifSame }, { alt });
  }
  const best = pawns(f.best, mover);
  const second = pawns(f.second, mover);
  const template =
    second <= -2 && best > -1
      ? t.afterLost
      : best >= 2 && second < 1
        ? t.afterWinGone
        : best >= 0.7 && second < 0.3
          ? t.afterAdvantageGone
          : best >= 0.7 && second < best / 2
            ? t.afterMostGone
            : t.afterWorse;
  return fill(template, { alt }, line);
}

/** The sentences for a move's facts, main fact first. `mover`: the side that played the move;
 *  `voice`: a coach's voice, the standard tone without one. */
export function sentences(facts: Fact[], mover: "white" | "black", cls: string, voice: Voicing | null = null): Sentence[] {
  const before = voicing;
  voicing = voice;
  try {
    return said(facts, mover, cls);
  } finally {
    voicing = before;
  }
}

/** One sentence per fact; `coach` set when a coach's template was used for it. */
function said(facts: Fact[], mover: "white" | "black", cls: string): Sentence[] {
  const each = (make: () => Sentence[]): Sentence[] => {
    spoke = false;
    const out = make();
    return voicing ? out.map((x) => ({ ...x, coach: spoke })) : out;
  };
  if (cls === "brilliant" || cls === "great") {
    const sac = facts.find((f) => f.kind === "sacrifice");
    return facts.flatMap((f) => each(() => [goodSentence(f, mover, sac)].filter((x): x is Sentence => x !== null)));
  }
  const t = tpl();
  return facts.flatMap((f, i): Sentence[] => each(() => {
    switch (f.kind) {
      case "allowsMate":
      case "missedMate":
        return [mateSentence(f)];
      case "allowsPromotion":
      case "missedPromotion":
        return [{
          segments: say(f.kind === "allowsPromotion" ? t.allowsPromotion : t.missedPromotion, { move: { move: f.line.key }, pawn: named(f.pawn) }, f.line),
          line: f.line,
        }];
      case "losesMaterial":
        return [{ segments: losesMaterial(f), line: f.line }];
      case "missedMaterial":
        return [{ segments: missedMaterial(f), line: f.line }];
      case "positional":
        return [{ segments: [{ text: positional(f) }], line: null, unsure: true }];
      case "evalSwing":
        // After a tactic: how much more there is.
        if (i > 0) {
          const miss = cls === "miss";
          return [{ segments: [{ text: fmt(use(miss ? t.partSwingMiss : t.partSwing), { score: formatScore(miss ? f.best : f.played) }) }], line: null }];
        }
        return [{ segments: [{ text: use(t[evalKey(f, mover, cls)]) }], line: null }];
      default:
        return [];
    }
  }));
}

/** "a, b and c" */
function join(items: string[]): string {
  if (items.length < 2) return items[0] ?? "";
  const head = items.slice(0, -1).reduce((a, b) => fmt(m.explain.positional.list, { a, b }));
  return fmt(m.explain.andList, { a: head, b: items[items.length - 1] });
}

/** The positional remark: what the side that moved is left with, and what the opponent gets. */
function positional(f: Extract<Fact, { kind: "positional" }>): string {
  const t = m.explain.positional;
  const v = positionalTpl();
  const phrase = (h: Hint): string => {
    switch (h.kind) {
      case "doubledPawns":
        return fmt(h.isolated ? t.doubledIsolated : t.doubledPawns, { file: h.file });
      case "isolatedPawn":
        return fmt(t.isolatedPawn, { file: h.file });
      case "badBishop":
        return fmt(t.badBishop, { colour: h.light ? t.light : t.dark });
      case "kingCover":
        return t.kingCover;
      case "passedPawn":
        return fmt(t.passedPawn, { file: h.file });
      case "bishopPair":
        return t.bishopPair;
      case "openFile":
        return fmt(t.openFile, { file: h.file });
    }
  };
  const theirs = (h: Hint) => h.kind === "passedPawn" || h.kind === "bishopPair" || h.kind === "openFile";
  const side = f.side === "white" ? t.white : t.black;
  const other = f.side === "white" ? t.black : t.white;
  const list = join(f.hints.filter((h) => !theirs(h)).map(phrase));
  const gains = join(f.hints.filter(theirs).map(phrase));
  if (list && gains) return fmt(use(v.leftWithAndGets), { side, list, other, gains });
  return list ? fmt(use(v.leftWith), { side, list }) : fmt(use(v.gets), { side: other, list: gains });
}

/** Squares to mark on the board for one fact. */
export function factSquares(fact: Fact | undefined): FactSquares {
  if (!fact) return { target: null, by: null };
  switch (fact.kind) {
    case "losesMaterial":
    case "missedMaterial":
    case "winsMaterial":
      // A pin that breaks: the piece that takes is the one that was pinned.
      return { target: fact.piece.square, by: (fact.motif?.kind === "pinBreaks" ? fact.motif.pinned : fact.motif?.by)?.square ?? null };
    case "allowsPromotion":
    case "missedPromotion":
    case "promotes":
      return { target: fact.square, by: fact.pawn.square };
    case "takesBack":
      return { target: fact.piece.square, by: null };
    default:
      return { target: null, by: null };
  }
}

/** The squares the board marks for a move: those of the first fact that names any. `won`
 *  when the piece is (or could have been) won by the mover, `lost` when the move loses it. */
export function moveMarks(facts: Fact[]): (FactSquares & { tone: "won" | "lost" }) | null {
  for (const f of facts) {
    const sq = factSquares(f);
    if (sq.target || sq.by) return { ...sq, tone: f.kind === "losesMaterial" || f.kind === "allowsPromotion" ? "lost" : "won" };
  }
  return null;
}

/** Whether a move takes back on the square the opponent's move before it just captured on. */
export function recaptures(node: { uci?: string; san?: string; parent?: { uci?: string; san?: string } } | undefined): boolean {
  const prev = node?.parent;
  if (!node?.uci || !node.san?.includes("x") || !prev?.uci || !prev.san?.includes("x")) return false;
  return node.uci.slice(2, 4) === prev.uci.slice(2, 4);
}

type MoveNode = Parameters<typeof recaptures>[0];

/** The key moments the review shows, in the overview and while stepping through: a Great move
 *  that only takes back what was just captured is not one. `main[i]` is the node of ply i + 1. */
export function keyMoments<T extends { ply: number; is_key_moment: boolean; class: string }>(moves: T[], main: MoveNode[]): T[] {
  return moves.filter((x) => x.is_key_moment && !(x.class === "great" && recaptures(main[x.ply - 1])));
}

/** A short summary of a move's main fact, for the key moments list (null if none). */
export function summary(facts: Fact[], mover: "white" | "black", cls: string): string | null {
  const t = m.explain.short;
  const motifName = (mo: Motif | null) => (mo && mo.kind !== "hanging" ? m.explain.motifNames[mo.kind] : "");
  const f = facts[0];
  if (!f) return null;
  const sacrificed = f.kind === "sacrifice" ? f : null;
  const g = sacrificed ? facts[1] : f;
  const sac = sacrificed ? fmt(t.sacrifice, { piece: pieceName(sacrificed.piece) }) : null;
  switch (g?.kind) {
    case "allowsMate":
      return g.moves === 1 ? t.allowsMate1 : fmt(t.allowsMate, { n: g.moves });
    case "missedMate":
      return g.moves === 1 ? t.missedMate1 : fmt(t.missedMate, { n: g.moves });
    case "allowsPromotion":
      return t.allowsPromotion;
    case "missedPromotion":
      return t.missedPromotion;
    case "losesMaterial": {
      const what = g.motif?.kind === "hanging" ? fmt(m.explain.the, { piece: pieceName(g.piece) }) : material(g, true);
      const mo = motifName(g.motif);
      return mo ? fmt(t.losesTo, { what, motif: mo }) : fmt(t.loses, { what });
    }
    case "missedMaterial": {
      const what = g.motif?.kind === "hanging" ? fmt(m.explain.the, { piece: pieceName(g.piece) }) : material(g, true);
      const mo = motifName(g.motif);
      return mo ? fmt(t.missedWith, { what, motif: mo }) : fmt(t.missed, { what });
    }
    case "mates":
      if (g.moves === 1) return t.checkmate;
      return sacrificed ? fmt(t.sacrificeMate, { piece: pieceName(sacrificed.piece), n: g.moves }) : fmt(t.mates, { n: g.moves });
    case "draws":
      return sacrificed ? fmt(t.sacrificeDraw, { piece: pieceName(sacrificed.piece) }) : t.draws;
    case "winsMaterial": {
      if (sac) return sac;
      const what = material(g, true);
      const mo = motifName(g.motif);
      if (g.back) return t.winsBack;
      return mo ? fmt(t.winsWith, { what, motif: mo }) : fmt(t.wins, { what });
    }
    case "promotes":
      return sac ?? t.promotes;
    case "takesBack":
      return t.takesBack;
    case "onlyMove":
      return t.onlyMove;
    case "evalSwing":
      if (sac) return sac;
      if (cls === "brilliant" || cls === "great") return null;
      return t[evalKey(g, mover, cls)];
    default:
      return sac;
  }
}
