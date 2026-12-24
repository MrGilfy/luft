// What is true on the board where a coach's line could be said (i18n/coach-lines.ts): the
// situations of a move, each with the piece it is about and the traits a line may ask for. All of
// it is read off the game, the facts (luft-core `explain`) and the engine's main line; a line that
// names a piece as lost needs that piece to be taken in that line.

import type { Chess } from "chessops/chess";
import { parseSquare, parseUci, makeSquare } from "chessops/util";
import type { Role, Square } from "chessops/types";
import { actKey, played, setup, type Board } from "./explain";
import { capture, captureWith, holds, inDanger, reach, saved, threatened, turnTo, winsGuarded } from "./exchange";
import type { MemoryId, SituationId } from "./i18n/coach-lines";
import type { Does, Fact, FactLine, MoveClassId, PieceAt, PieceName, Side } from "./ipc";
import type { Idea } from "./lesson";

/** What a line may ask for. */
export type Trait =
  // A piece won or lost along the line.
  | "falls" // the piece is really taken, and that wins material
  | "atOnce" // by the line's first move
  | "soon" // by its second move at the latest
  | "later" // not by its first move
  | "general" // material is won: only where no more exact line fits
  | "noGuard" // nothing guards it and nothing can take back
  | "guarded" // it looks guarded
  | "far" // the attack comes from four squares away or more
  | "quiet" // the first move neither takes nor checks
  | "named" // a tactic was found
  | "noMotif" // none was
  | "starts" // the tactic begins with the line's first move
  | "two" // it hits exactly two pieces
  | "fork" | "pin" | "skewer" | "discoveredAttack" | "removesDefender" | "trapped"
  | "goneNext" // at your next move the piece is no longer free
  | "stillThere" // the piece survived the move
  // The best reply.
  | "bestReply" // the engine's main line begins with it
  | "wins" // they win something by it when all captures are over
  | "mustAnswer" // the best answer has to save the piece
  | "mustRun" // the piece has to move away
  | "stays" // the piece is not lost
  // A piece that needed help.
  | "threatened" // it was really in danger before the move
  | "otherPiece" // another piece moved
  | "stillThreatened"
  | "fallsAfter" // it is lost after the move
  | "busy" // two pieces or more were attacked
  // Your good move.
  | "threat" // the attack threatens to win something
  | "safe" // the piece stands safe now
  | "backwards" // it moved back
  | "firstGuard" // nothing guarded it before
  | "costly" // taking it would cost them
  | "strong" // rated Excellent or better: only then a line may praise
  | "modest" // rated Good
  | "short" // castled on the short side
  | "notPawn" // the piece is no pawn
  | "pawn" // a pawn moved
  | "toKing" | "toQueen" // what stands behind the pinned piece
  | "frozen" // the pinned piece has no legal move
  // Mates, trades, their mistakes.
  | "one" // mate with the next move
  | "backRank" // the king is shut in by its own pawns
  | "byPawn" // a pawn takes
  | "takesBack" // you can take back
  | "goesOn" // it is not the game's last move
  | "byKnight" // a knight moved
  | "wider" // the piece reaches more squares than before
  | "covered"; // the piece that takes back guarded the square before

/** A situation a move is in: what a coach's line can be about. */
export interface Happening {
  situation: SituationId;
  /** The kind of the piece the line names. */
  piece: PieceName | null;
  /** Where it stands after the move, when its side has two of the kind and the facts mark none. */
  square: string | null;
  traits: ReadonlySet<Trait>;
  /** The line "Show how" plays. */
  line: FactLine | null;
  /** It says the move's first fact, or all of them. */
  covers?: "fact" | "all";
}

const WORTH: Record<Role, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 0 };
const other = (c: Side): Side => (c === "white" ? "black" : "white");
export const isProblem = (c: MoveClassId) => c === "inaccuracy" || c === "mistake" || c === "miss" || c === "blunder";
export const isGood = (c: MoveClassId) => c === "brilliant" || c === "great" || c === "best" || c === "excellent" || c === "good";

const at = (square: string): Square => parseSquare(square) ?? 0;
const is = (pos: Chess, square: Square, role: string, color: Side) => {
  const p = pos.board.get(square);
  return p?.role === role && p.color === color;
};
const attackers = (pos: Chess, square: Square, by: Side) => pos.kingAttackers(square, by, pos.board.occupied);

/** The other side could not win the piece by taking it, all that follows on its square played out. */
export function secure(pos: Chess, square: Square): boolean {
  return !!pos.board.get(square) && !inDanger(pos, square);
}

/** What becomes of a piece along a line of moves. */
interface Fate {
  /** The move that takes it (0: the first), -1 when it stays. */
  taken: number;
  /** What its side has lost when the captures after that are over, in pawns. */
  loss: number;
  /** The same at the line's end. */
  end: number;
}

export function fate(start: Chess, line: readonly string[], square: Square): Fate {
  const owner = start.board.get(square)?.color;
  let pos = start;
  let where = square;
  let taken = -1;
  let loss = 0;
  const sums: number[] = [];
  for (const uci of line) {
    const move = parseUci(uci);
    const next = played(pos, uci);
    if (!move || !("from" in move) || !next) break;
    const mine = pos.turn === owner;
    const victim = pos.board.get(move.to);
    const passant = pos.board.getRole(move.from) === "pawn" && move.to === pos.epSquare;
    const cap: Role | null = passant ? "pawn" : victim && victim.color !== pos.turn ? victim.role : null;
    if (cap) loss += (mine ? -1 : 1) * WORTH[cap];
    if (move.promotion) loss += (mine ? -1 : 1) * (WORTH[move.promotion] - 1);
    if (taken < 0 && cap && !mine && move.to === where) taken = sums.length;
    if (taken < 0 && move.from === where) where = move.to;
    sums.push(loss);
    pos = next;
  }
  let k = taken;
  while (k >= 0 && k + 1 < sums.length && sums[k + 1] !== sums[k]) k++;
  return { taken, loss: k >= 0 ? sums[k] : 0, end: sums.at(-1) ?? 0 };
}

const lost = (f: Fate) => f.taken >= 0 && f.loss > 0;
const distance = (uci: string) => Math.max(Math.abs(uci.charCodeAt(0) - uci.charCodeAt(2)), Math.abs(Number(uci[1]) - Number(uci[3])));

/** Whether anything can take back on a move's square. */
function takenBack(pos: Chess, uci: string): boolean {
  const next = played(pos, uci);
  const to = at(uci.slice(2, 4));
  return !!next && [...next.allDests()].some(([, dests]) => dests.has(to));
}

/** Where the piece of a fact stands now: the fact names the square it is taken on. */
function standing(start: Chess, line: readonly string[], piece: PieceAt): Square | null {
  if (is(start, at(piece.square), piece.piece, piece.color)) return at(piece.square);
  for (const s of start.board.pieces(piece.color, piece.piece)) {
    const f = fate(start, line, s);
    if (f.taken >= 0 && line[f.taken].slice(2, 4) === piece.square) return s;
  }
  return null;
}

/** The traits of a piece won along a fact's line. */
function lossTraits(start: Chess, square: Square, f: Won): Set<Trait> {
  const t = new Set<Trait>();
  const line = f.line.uci;
  const w = fate(start, line, square);
  const color = start.board.get(square)!.color;
  const guarded = attackers(start, square, color).nonEmpty();
  if (lost(w)) {
    t.add("falls");
    t.add(w.taken === 0 ? "atOnce" : "later");
    if (w.taken <= 2) t.add("soon");
  }
  if (lost(w) || w.end > 0) t.add("general");
  if (guarded) t.add("guarded");
  if (w.taken === 0 && !guarded && !takenBack(start, line[0])) t.add("noGuard");
  if (w.taken === 0 && distance(line[0]) >= 4) t.add("far");
  const motif = f.motif && f.motif.kind !== "hanging" ? f.motif : null;
  if (motif) {
    t.add("named");
    if (motif.kind !== "threat" && motif.kind !== "pinBreaks") t.add(motif.kind);
    if ("targets" in motif && motif.targets.length === 2) t.add("two");
    if (f.line.motif === 0) t.add("starts");
  } else {
    t.add("noMotif");
    if (w.taken >= 0 && w.taken <= 2) t.add("starts");
  }
  const first = played(start, line[0]);
  if (first && !first.isCheck() && !start.board.occupied.has(at(line[0].slice(2, 4)))) t.add("quiet");
  return t;
}

function idea<K extends Idea["kind"]>(ideas: readonly Idea[] | undefined, kind: K): Extract<Idea, { kind: K }> | undefined {
  return ideas?.find((x): x is Extract<Idea, { kind: K }> => x.kind === kind);
}

// ---------- What matters about a move ----------

/** What a move does with only the ideas that matter: true is not enough ("it guards your pawn",
 *  which nobody could take). An attack counts when it threatens to win something, a guard or a
 *  retreat when the piece could be won before and cannot any more, a pin when the piece behind would
 *  fall, a capture (`won`) when it wins material; a check alone never does. */
export function weigh(before: Chess | null, does: Does | null | undefined, won = false): Does | null {
  const after = played(before, does?.uci);
  if (!before || !after || !does) return does ?? null;
  const [from, to] = [at(does.uci.slice(0, 2)), at(does.uci.slice(2, 4))];
  if (idea(does.ideas, "castles")) return does;
  const hits = threatened(before, after, to);
  const piece = hits.find((x) => x.piece !== "pawn");
  const ideas = does.ideas.flatMap((x): Idea[] => {
    switch (x.kind) {
      case "attacksPiece": case "attacksPawn": case "defends": case "retreats": case "givesCheck":
        return [];
      case "attacksDefender": return winsGuarded(after, to, x.target, x.defended) ? [x] : [];
      case "pins": return holds(after, to, x.piece, x.to) ? [x] : [];
      case "takes": return !won || gains(before, does.uci) ? [x] : [];
      default: return [x];
    }
  });
  if (piece) ideas.push({ kind: "attacksPiece", target: piece });
  const guarded = saved(before, after, from, to)[0];
  if (guarded) ideas.push({ kind: "defends", target: guarded });
  const role = before.board.getRole(from)!;
  if (role !== "pawn" && role !== "king" && inDanger(before, from) && !inDanger(after, to)) ideas.push({ kind: "retreats", piece: { piece: role, square: makeSquare(to), color: before.turn } });
  if (!piece && hits[0]) ideas.push({ kind: "attacksPawn", target: hits[0] });
  return { ...does, ideas };
}

const gains = (before: Chess, uci: string) => captureWith(before, at(uci.slice(0, 2)), at(uci.slice(2, 4))) > 0;

/** A game's move as the coaches see it: only what matters of what it, the best reply and the
 *  better move do. */
export function weighed(board: Board): Board {
  const before = setup(board.fen);
  const after = played(before, board.uci);
  const i = board.ideas;
  return i && before && after ? { ...board, ideas: { ...i, reply: weigh(after, i.reply), best: weigh(before, i.best, true) } } : board;
}

/** What the game knows beyond the position. */
export interface Course {
  /** Squares a piece has moved from or to so far. */
  touched: ReadonlySet<string>;
  /** The game is still in its opening. */
  opening: boolean;
  /** One side is winning without a doubt. */
  decided?: boolean;
  endgame?: boolean;
}

/** Why a good move was good: the situation the coaches have lines for, and the same in the plain
 *  words, which stand in where a coach has no line that fits. */
export interface Reason {
  situation: SituationId | null;
  piece: PieceName | null;
  square: Square | null;
  traits: Trait[];
  /** What the move does, cut to this one reason. */
  plain: Does | null;
}

const HOME: Partial<Record<Role, readonly string[]>> = { knight: ["b", "g"], bishop: ["c", "f"], rook: ["a", "h"], queen: ["d"] };
const canCastle = (pos: Chess) => {
  const king = pos.board.kingOf(pos.turn);
  return king !== undefined && pos.dests(king).intersects(pos.board.pieces(pos.turn, "rook"));
};
const CENTRE = ["d4", "e4", "d5", "e5"].map((s) => at(s));

/** How a move develops: it makes castling possible, opens a bishop's way, brings a piece out for the
 *  first time, opens a long way for the queen or a rook, or puts a piece on a more active square. A
 *  capture is no developing move. */
function developing(before: Chess, after: Chess, does: Does, course: Course): Reason | null {
  const me = before.turn;
  const [from, to] = [at(does.uci.slice(0, 2)), at(does.uci.slice(2, 4))];
  const role = before.board.getRole(from)!;
  if (role === "king" || before.board.occupied.has(to)) return null;
  const reason = (situation: SituationId, piece: PieceName, square: Square, traits: Trait[] = []): Reason => ({ situation, piece, square, traits, plain: null });
  // The last piece between the king and a rook.
  const king = before.board.kingOf(me)!;
  const beyond = (s: Square) => s >> 3 === king >> 3 && from >> 3 === king >> 3 && (from - king) * (s - from) > 0;
  if (role !== "pawn" && !canCastle(before) && canCastle(turnTo(after, me)) && [...before.board.pieces(me, "rook")].some(beyond))
    return reason("allowsCastling", role, to);
  /** A piece that was shut in and has at least `more` squares more now. */
  const freed = (kind: PieceName, more: number): Reason | null => {
    const s = [...after.board.pieces(me, kind)].find((x) => x !== to && reach(before, x) <= 1 && reach(after, x) >= reach(before, x) + more);
    return s === undefined || !course.opening ? null : reason("opensPath", kind, s, role === "knight" ? ["byKnight"] : []);
  };
  const bishop = freed("bishop", 2);
  if (bishop) return bishop;
  const wider = reach(after, to) > reach(before, from);
  const minor = role === "knight" || role === "bishop";
  const home = makeSquare(from);
  if (HOME[role]?.includes(home[0]) && home[1] === (me === "white" ? "1" : "8") && !course.touched.has(home) && (minor || (course.opening && wider)))
    return reason("comesOut", role, to, wider ? ["wider"] : []);
  const heavy = freed("queen", 4) ?? freed("rook", 4);
  if (heavy) return heavy;
  if (!course.opening || role === "pawn") return null;
  const central = (pos: Chess, s: Square) => CENTRE.filter((c) => c === s || attackers(pos, c, me).has(s)).length;
  const forward = ((to >> 3) - (from >> 3)) * (me === "white" ? 1 : -1) >= 0;
  return forward && reach(after, to) >= reach(before, from) + 2 && central(after, to) >= central(before, from) && !inDanger(after, to) ? reason("moreActive", role, to) : null;
}

/** The one reason for your good move, by rank: mate and tactics, material, a real danger met,
 *  castling, a real threat, development, the center, the rest. Null: nothing that matters. */
export function reasonFor(before: Chess, after: Chess, does: Does, earlier: Board | null, board: Board, course: Course): Reason | null {
  const me = before.turn;
  const uci = does.uci;
  const to = at(uci.slice(2, 4));
  const d = weigh(before, does)!;
  const say = (ideas: Idea[], more: Partial<Reason> = {}): Reason => ({ situation: null, piece: null, square: null, traits: [], plain: { uci, develops: does.develops, ideas, threatensMate: false }, ...more });
  const hit = idea(d.ideas, "attacksPiece");
  const pins = idea(d.ideas, "pins");
  // Mate and tactics.
  if (d.threatensMate) return { ...say([]), plain: { ...d, ideas: [] } };
  const pinning = () => {
    const behind: Trait[] = pins!.to === "king" ? ["toKing"] : pins!.to === "queen" ? ["toQueen"] : [];
    const s = at(pins!.piece.square);
    return say([pins!], { situation: "pins", piece: pins!.piece.piece, square: s, traits: turnTo(after, other(me)).dests(s).isEmpty() ? [...behind, "frozen"] : behind });
  };
  if (pins && hit && hit.target.square === pins.piece.square) return pinning();
  // Material.
  const back = idea(d.ideas, "takesBack");
  if (back) return say([back], { situation: "takesBack", piece: back.piece as PieceName, traits: takesBackTraits(earlier, board, me) });
  const takes = idea(d.ideas, "takes");
  const taking = () => say([takes!], { situation: "takes", piece: takes!.piece.piece });
  if (takes && gains(before, uci)) return taking();
  // A real danger met.
  const guards = idea(d.ideas, "defends");
  const runs = idea(d.ideas, "retreats");
  if (guards && (!runs || WORTH[guards.target.piece] > WORTH[runs.piece.piece])) {
    const s = at(guards.target.square);
    const t: Trait[] = [];
    if (attackers(before, s, me).isEmpty()) t.push("firstGuard");
    if ((capture(after, s) ?? 0) < 0) t.push("costly");
    return say([guards], { situation: "protects", piece: guards.target.piece, square: s, traits: t });
  }
  if (runs) {
    const t: Trait[] = ["safe"];
    if ((Number(uci[3]) - Number(uci[1])) * (me === "white" ? 1 : -1) < 0) t.push("backwards");
    return say([runs], { situation: "retreats", piece: runs.piece.piece, traits: t });
  }
  const blocks = idea(d.ideas, "blocksCheck");
  if (blocks) return say([blocks]);
  // Castling.
  const castles = idea(d.ideas, "castles");
  if (castles) return say([castles], { situation: "castles", traits: castles.long ? [] : ["short"] });
  // A trade that is taken back at once: what the piece looks at from there does not matter.
  if (takes && inDanger(after, to)) return taking();
  // A real threat.
  if (hit) return say([hit], { situation: "attacks", piece: hit.target.piece, square: at(hit.target.square), traits: ["threat", "notPawn"] });
  const guard = idea(d.ideas, "attacksDefender");
  if (guard) return say([guard]);
  // A piece held in front of the king or a dearer one.
  if (pins) return pinning();
  // With a check, or in a game long won, a pawn is not what the move is about.
  const pawn = after.isCheck() || course.decided ? undefined : idea(d.ideas, "attacksPawn");
  if (pawn) return say([pawn], { situation: "attacks", piece: "pawn", square: at(pawn.target.square), traits: ["threat"] });
  // Development.
  const dev = developing(before, after, does, course);
  if (dev) return dev;
  // The center: worth a word while there is a game to play in it.
  const centre = idea(d.ideas, "takesCentre") ?? idea(d.ideas, "broadCentre");
  if (centre && !course.decided && !course.endgame) return say([centre], { situation: "centre", traits: ["pawn"] });
  // The rest: true, and at least what the move is about.
  if (takes) return taking();
  const trade = idea(d.ideas, "offersTrade");
  if (trade && (capture(after, to) ?? 0) === 0) return say([trade], { situation: "trade", piece: trade.piece as PieceName });
  const challenge = idea(d.ideas, "challenges");
  if (challenge && captureWith(turnTo(after, me), to, at(challenge.target.square)) >= 0) return say([challenge]);
  return null;
}

/** The ways of developing, the one that matters most first. */
export const DEVELOPMENT: readonly SituationId[] = ["allowsCastling", "opensPath", "comesOut", "moreActive"];

/** The situations a move of the game is in, the most telling first. `next`: the same side's next
 *  move, `earlier`: the position before the move that came before, `reason`: why your good move was
 *  good, `goesOn`: another move was played after it. The board's ideas are the weighed ones. */
export function happenings(user: Side, color: Side, cls: MoveClassId, facts: readonly Fact[], board: Board, next: Board | null, earlier: Board | null, reason: Reason | null = null, goesOn = true): Happening[] {
  const before = setup(board.fen);
  const after = played(before, board.uci);
  if (!before || !after || !board.uci) return [];
  const out: Happening[] = [];
  const you = color === user;
  const f = facts[0];
  const add = (situation: SituationId, piece: PieceName | null, traits: Iterable<Trait>, square: Square | null = null, line: FactLine | null = null, covers?: Happening["covers"]) => {
    const there = square === null ? undefined : after.board.get(square);
    const alike = there ? after.board.pieces(there.color, there.role).size() > 1 : false;
    out.push({ situation, piece, square: square !== null && alike ? makeSquare(square) : null, traits: new Set([...traits, cls !== "good" ? "strong" : "modest"]), line, ...(covers ? { covers } : {}) });
  };

  if (isProblem(cls) && you && (f?.kind === "allowsMate" || f?.kind === "missedMate")) {
    const t: Trait[] = [];
    if (f.moves === 1) t.push("one");
    if (f.back_rank) t.push("backRank");
    add(f.kind, null, t, null, f.line, "fact");
  }
  if (isProblem(cls) && you && (f?.kind === "allowsPromotion" || f?.kind === "missedPromotion")) add(f.kind, null, [], null, f.line, "fact");
  if (isProblem(cls) && you && f?.kind === "losesMaterial") {
    const square = at(f.piece.square);
    const end = is(after, square, f.piece.piece, f.piece.color) ? fate(after, f.line.uci, square) : null;
    if (end && lost(end)) {
      const t: Trait[] = ["falls"];
      if (end.taken === 0) t.push("atOnce");
      // It stood there in danger already, and another piece moved.
      if (f.already && is(before, square, f.piece.piece, f.piece.color) && inDanger(before, square)) add("ignoredThreat", f.piece.piece, t, null, f.line);
      if (badTrade(f) && end.taken === 0) {
        if (f.motif!.kind === "hanging" && f.motif!.by.piece === "pawn") t.push("byPawn");
        if (takenBack(after, f.line.uci[0])) t.push("takesBack");
        add("badTrade", f.piece.piece, t, null, f.line);
      }
    }
  }
  if (isProblem(cls) && f?.kind === "losesMaterial" && !(f.already && !f.motif)) {
    const square = standing(after, f.line.uci, f.piece);
    const t: Iterable<Trait> = square === null ? ["general"] : lossTraits(after, square, f);
    if (isFree(f)) add(you ? "hanging" : "theyHang", f.piece.piece, t, null, f.line);
    else if (you && !badTrade(f)) add("tactic", f.piece.piece, t, null, f.line);
  }
  if (isProblem(cls) && f?.kind === "missedMaterial") {
    const square = standing(before, f.line.uci, f.piece);
    if (square === null) {
      if (you) add("missedTactic", null, ["general"], null, f.line);
    } else if (!you || isFree(f) || !badTrade(f)) {
      const t = lossTraits(before, square, f);
      if (is(after, square, f.piece.piece, f.piece.color)) t.add("stillThere");
      const then = setup(next?.fen);
      if (then && (!is(then, square, f.piece.piece, f.piece.color) || attackers(then, square, f.piece.color).nonEmpty())) t.add("goneNext");
      if (!you) add("theyMissed", f.piece.piece, t, null, f.line);
      else add(isFree(f) ? "missedFree" : "missedTactic", f.piece.piece, t, null, f.line);
    }
  }
  if (isProblem(cls) && you && f?.kind === "evalSwing") {
    const taken = cls === "miss" ? null : greed(before, after, board);
    if (taken) add("grab", taken, []);
    swing(before, after, board, add);
  }
  if (isProblem(cls) && !you && f?.kind === "evalSwing") add("theirSlip", null, goesOn ? ["goesOn"] : []);
  if (isGood(cls) && you) {
    if (cls === "great" && plainGood(cls, facts) && facts.some((x) => x.kind === "onlyMove")) add("great", null, []);
    // A mate far away is not what a capture that wins a piece is about.
    const won = before.board.getRole(at(board.uci.slice(2, 4)));
    if (f?.kind === "mates" && f.moves > FAR_MATE && won && won !== "pawn" && gains(before, board.uci)) add("takes", won, [], null, null, "fact");
    if (f?.kind === "sacrifice" && givenUp(after, f)) add("sacrifice", f.piece.piece, [], null, f.line, "all");
    if (f?.kind === "promotes" && board.uci.endsWith("q")) add("promotes", null, [], null, f.line, "fact");
    // The move itself takes the piece it wins, and there is no more to it.
    if (f?.kind === "winsMaterial" && !f.back && (!f.motif || f.motif.kind === "hanging") && f.piece.square === board.uci.slice(2, 4) && is(before, at(f.piece.square), f.piece.piece, f.piece.color)) add("takes", f.piece.piece, [], null, f.line, "fact");
    if (f?.kind === "takesBack") add("takesBack", f.piece.piece, takesBackTraits(earlier, board, color));
    else if (reason?.situation) add(reason.situation, reason.piece, reason.traits, reason.square);
  }
  return out;
}

/** Whether a good move has no fact of its own, so that what it does is told. */
export const plainGood = (cls: MoveClassId, facts: readonly Fact[]) => isGood(cls) && !facts.some((x) => x.kind !== "evalSwing" && x.kind !== "onlyMove");

/** A capture that costs more than it brings: their best reply takes something worth more than what you
 *  took, and in the end you are behind. What you took, or null. */
export function greed(before: Chess, after: Chess, board: Board): PieceName | null {
  const to = at(board.uci!.slice(2, 4));
  const won = before.board.get(to);
  const main = board.reply ?? [];
  if (!won || won.color === before.turn || !main[0] || board.prev?.slice(2, 4) === board.uci!.slice(2, 4)) return null;
  const square = at(main[0].slice(2, 4));
  const role = after.board.get(square)?.color === before.turn ? after.board.getRole(square)! : null;
  return role && WORTH[role] > WORTH[won.role] && fate(after, main, square).loss > WORTH[won.role] ? won.role : null;
}

/** A mate in more moves than this is far away. */
const FAR_MATE = 5;

/** The piece of a sacrifice is really given up: taken, and not won back in the same exchange. A trade
 *  of queens gives up nothing, also when a pawn falls right after it. */
function givenUp(after: Chess, f: Extract<Fact, { kind: "sacrifice" }>): boolean {
  const square = at(f.piece.square);
  if (!is(after, square, f.piece.piece, f.piece.color)) return false;
  const end = fate(after, f.line.uci.slice(1), square);
  return end.taken >= 0 && end.loss >= Math.min(2, WORTH[f.piece.piece]);
}

/** A move's facts without a sacrifice that is none: where it brings nothing that can be named, the
 *  piece has to be given up, and a sacrifice of theirs "for the attack" has to show one, with a check. */
export function honest(user: Side, facts: Fact[], board: Board | null): Fact[] {
  const f = facts[0];
  const before = f?.kind === "sacrifice" && board ? setup(board.fen) : null;
  const after = before ? played(before, board!.uci) : null;
  if (f?.kind !== "sacrifice" || !before || !after || (facts[1] && !["evalSwing", "onlyMove"].includes(facts[1].kind))) return facts;
  const checks = f.line.san.some((x, i) => i % 2 === 0 && /[+#]$/.test(x));
  return givenUp(after, f) && (before.turn === user || checks) ? facts : facts.slice(1);
}

type Won = Extract<Fact, { kind: "losesMaterial" | "missedMaterial" }>;
/** The piece can be taken and nothing guards it. */
const isFree = (f: Won) => f.motif?.kind === "hanging" && !f.motif.defended;
/** It is guarded, but something cheaper takes it: the coaches keep their wording for that. */
const badTrade = (f: Won) => f.motif?.kind === "hanging" && f.motif.defended && WORTH[f.motif.by.piece] < WORTH[f.piece.piece] && f.motif.by.piece !== "king";

/** What is left for the composed sentences once a coach's own lines had their turn: a situation
 *  they cover is not told in the old words, whether a line was found or not. `told`: so is what
 *  your good move does. */
export function sentenceCovered(you: boolean, found: readonly Happening[], said: Happening | null, all: readonly Fact[], board: Board, told: boolean): { facts: Fact[]; board: Board } {
  const f = all[0];
  // A second piece lost or missed is such a situation too, and not the move's main point.
  const facts = all.filter((x, i) => i === 0 || !((x.kind === "losesMaterial" && (you ? !badTrade(x) : isFree(x))) || (x.kind === "missedMaterial" && (!you || isFree(x) || !badTrade(x)))));
  // Their mistake: that they had something better is said in the coach's own lines only, and "it costs
  // more than it brings" only where it does.
  const before = setup(board.fen);
  const after = played(before, board.uci);
  const grab = you || !before || !after || !greed(before, after, board);
  if (found.some((h) => h.covers === "all")) return { facts: [], board: { ...board, covered: { reply: true, best: true, played: true, grab } } };
  if (found.some((h) => h.line || h.covers) || (found[0]?.situation === "takesBack" && f?.kind === "takesBack")) {
    return { facts: facts.slice(1), board: { ...board, covered: { reply: true, best: true, played: true, grab } } };
  }
  // Guarded, and still lost: no piece "left unprotected".
  const rest = facts.map((x, i) => (i === 0 && (x.kind === "losesMaterial" || x.kind === "missedMaterial") && x.motif?.kind === "hanging" && x.motif.defended && !badTrade(x) ? { ...x, motif: null } : x));
  const best = board.ideas?.best;
  const helps = !!best && !idea(best.ideas, "castles") && (actKey(best, "instead") === "defends" || (actKey(best, "instead") === null && !!idea(best.ideas, "retreats")));
  return {
    facts: rest,
    board: {
      ...board,
      covered: {
        reply: found.some((h) => h.situation === "replyTakes" || h.situation === "replyAttacks") || said?.situation === "theirSlip",
        grab,
        best: !you || (helps && found.some((h) => h.situation === "needsHelp")) || said?.situation === "needsHelp",
        played: told,
      },
    },
  };
}

type Add = (situation: SituationId, piece: PieceName | null, traits: Iterable<Trait>, square?: Square | null) => void;

/** A mistake without a tactic: what the best reply does, and a piece of yours that needed help. */
function swing(before: Chess, after: Chess, board: Board, add: Add): void {
  const { reply, best } = board.ideas ?? {};
  const main = board.reply ?? [];
  const me = before.turn;
  const act = reply ? actKey(reply, "can") : null;
  const bestReply = !!reply && main[0] === reply.uci;
  if (reply && act === "takes") {
    const piece = idea(reply.ideas, "takes")!.piece;
    const f = fate(after, bestReply ? main : [reply.uci], at(piece.square));
    const t: Trait[] = [];
    if (f.taken === 0) t.push("atOnce");
    if (bestReply) t.push("bestReply");
    if (f.loss > 0) t.push("wins");
    add("replyTakes", piece.piece, t);
  }
  for (const piece of [idea(best?.ideas, "retreats") && best ? { square: at(best.uci.slice(0, 2)) } : null, idea(best?.ideas, "defends") ? { square: at(idea(best?.ideas, "defends")!.target.square) } : null]) {
    const square = piece?.square;
    const mine = square === undefined ? undefined : before.board.get(square);
    if (square === undefined || !mine || mine.color !== me) continue;
    const t: Trait[] = [];
    if (!secure(before, square)) t.push("threatened");
    const attacked = [...before.board[me]].filter((s) => !["pawn", "king"].includes(before.board.getRole(s)!) && attackers(before, s, other(me)).nonEmpty());
    if (attacked.length >= 2) t.push("busy");
    if (board.uci!.slice(0, 2) !== makeSquare(square) && is(after, square, mine.role, me)) {
      t.push("otherPiece");
      if (!secure(after, square)) t.push("stillThreatened");
      if (lost(fate(after, main, square))) t.push("fallsAfter");
    }
    add("needsHelp", mine.role, t, square);
  }
  if (reply && act === "attacksPiece") {
    const piece = idea(reply.ideas, "attacksPiece")!.target;
    const square = at(piece.square);
    const then = played(after, reply.uci);
    const answer = bestReply ? main[1] : undefined;
    const t: Trait[] = [];
    if (bestReply) t.push("bestReply");
    if (!lost(fate(after, bestReply ? main : [reply.uci], square))) t.push("stays");
    if (then && answer) {
      const runs = answer.slice(0, 2) === piece.square;
      const saved = played(then, answer);
      if (runs) t.push("mustRun");
      if (!secure(then, square) && (runs || (saved && secure(saved, square)))) t.push("mustAnswer");
    }
    add("replyAttacks", piece.piece, t, square);
  }
}

function takesBackTraits(earlier: Board | null, board: Board, me: Side): Trait[] {
  const then = setup(earlier?.fen);
  const to = board.uci!.slice(2, 4);
  return then && earlier?.uci?.slice(2, 4) === to && attackers(then, at(to), me).has(at(board.uci!.slice(0, 2))) ? ["covered"] : [];
}

// ---------- Over the game ----------

export interface GameMove {
  ply: number;
  color: Side;
  class: MoveClassId;
  phase?: "opening" | "middlegame" | "endgame";
  /** The mover's expected points, 0 to 1. */
  ep_before?: number;
  ep_after?: number;
}

/** An event of the whole game, at the move where it becomes true. */
export interface MemoryEvent {
  kind: MemoryId;
  ply: number;
  piece: PieceName | null;
}

/** Lost below this, back above the other (expected points). */
const LOST = 0.12;
const BACK = 0.5;
/** Strong moves in a row right after a mistake. */
const RUN = 3;

/** Your pieces taken for free: nothing guarded them, you could not take back, and you got no
 *  piece for them the move before or after. Pawns do not count. */
function takenForFree(user: Side, moves: readonly GameMove[], board: (ply: number) => Board | null): { ply: number; piece: PieceName; none: boolean }[] {
  const out: { ply: number; piece: PieceName; none: boolean }[] = [];
  /** What a move takes, null when nothing or a pawn. */
  const takes = (ply: number): Role | null => {
    const b = board(ply);
    const role = setup(b?.fen)?.board.getRole(at(b!.uci?.slice(2, 4) ?? "a1"));
    const own = setup(b?.fen)?.board.get(at(b!.uci?.slice(2, 4) ?? "a1"))?.color === setup(b?.fen)?.turn;
    return role && role !== "pawn" && !own ? role : null;
  };
  for (const mv of moves) {
    if (mv.color === user || isProblem(mv.class)) continue;
    const b = board(mv.ply);
    const pos = setup(b?.fen);
    if (!b?.uci || !pos) continue;
    const role = takes(mv.ply);
    const square = at(b.uci.slice(2, 4));
    if (!role || role === "king" || attackers(pos, square, user).nonEmpty() || takenBack(pos, b.uci)) continue;
    if (board(mv.ply - 1)?.uci && takes(mv.ply - 1)) continue;
    const after = played(pos, b.uci);
    if (board(mv.ply + 1)?.uci && (takes(mv.ply + 1) || played(after, board(mv.ply + 1)!.uci)?.isCheckmate())) continue;
    out.push({ ply: mv.ply, piece: role, none: after?.board.pieces(user, role).isEmpty() ?? false });
  }
  return out;
}

/** Everything a coach could remember in this game, the most telling first. */
export function memories(user: Side, moves: readonly GameMove[], facts: (ply: number) => readonly Fact[], board: (ply: number) => Board | null): MemoryEvent[] {
  const out: MemoryEvent[] = [];
  const free = takenForFree(user, moves, board);
  if (free[2]) out.push({ kind: "third", ply: free[2].ply, piece: free[2].piece });
  const seen = new Map<PieceName, number>();
  for (const x of free) {
    const n = (seen.get(x.piece) ?? 0) + 1;
    seen.set(x.piece, n);
    if (n === 2 && x.none && x.piece !== "queen") out.push({ kind: "sameKind", ply: x.ply, piece: x.piece });
  }
  const mine = moves.filter((x) => x.color === user);
  // Mate on the board says more than how the game went before.
  const mating = (x: GameMove) => facts(x.ply).some((f) => f.kind === "mates");
  const mates = mine.filter((x) => isProblem(x.class) && facts(x.ply)[0]?.kind === "missedMate");
  if (mates[1]) out.push({ kind: "mateTwice", ply: mates[1].ply, piece: null });
  let low = 1;
  for (const x of mine) {
    low = Math.min(low, x.ep_before ?? 1);
    if (low < LOST && (x.ep_after ?? 0) > BACK && !isProblem(x.class) && !mating(x)) {
      out.push({ kind: "comeback", ply: x.ply, piece: null });
      break;
    }
  }
  let run = -1;
  for (const x of mine) {
    if (isProblem(x.class) && x.class !== "inaccuracy") run = 0;
    else if (run >= 0) run = isGood(x.class) && x.class !== "good" ? run + 1 : -1;
    if (run === RUN && !mating(x)) {
      out.push({ kind: "goodRun", ply: x.ply, piece: null });
      break;
    }
  }
  return out;
}
