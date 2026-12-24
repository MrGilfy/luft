// What a capture is worth when everything that follows on its square is played out, and what that
// says about a move: which piece it saves, which it threatens to win. Counting guards is not
// enough: a piece attacked twice and guarded once falls, one attacked by the queen and guarded by a
// pawn does not. Only legal captures count, so a pinned guard guards nothing.

import { attacks } from "chessops/attacks";
import type { Chess } from "chessops/chess";
import { makeSquare, parseSquare } from "chessops/util";
import type { Role, Square } from "chessops/types";
import type { PieceAt, Side } from "./ipc";

const WORTH: Record<Role, number> = { pawn: 1, knight: 3, bishop: 3, rook: 5, queen: 9, king: 0 };
const other = (c: Side): Side => (c === "white" ? "black" : "white");

/** The position with this side to move, as if the other had passed. */
export function turnTo(pos: Chess, side: Side): Chess {
  if (pos.turn === side) return pos;
  const p = pos.clone();
  p.turn = side;
  p.epSquare = undefined;
  return p;
}

/** The pieces of the side to move that may take on a square, the cheapest first. */
function takers(pos: Chess, square: Square): Square[] {
  const ctx = pos.ctx();
  const rank = (s: Square) => WORTH[pos.board.getRole(s)!] || 90;
  return [...pos.kingAttackers(square, pos.turn, pos.board.occupied)].filter((s) => pos.dests(s, ctx).has(square)).sort((a, b) => rank(a) - rank(b));
}

/** What the side to move wins, in pawns, by taking on `square` with the piece on `from`, when both
 *  sides then take back there as long as it pays. Negative: the capture loses. */
export function captureWith(pos: Chess, from: Square, square: Square): number {
  const victim = pos.board.getRole(square);
  const role = pos.board.getRole(from);
  if (!victim || !role) return 0;
  const next = pos.clone();
  const promotes = role === "pawn" && (square < 8 || square >= 56);
  next.play({ from, to: square, ...(promotes ? { promotion: "queen" as const } : {}) });
  const [back] = takers(next, square);
  return WORTH[victim] + (promotes ? 8 : 0) - (back === undefined ? 0 : Math.max(0, captureWith(next, back, square)));
}

/** The most the side to move wins by taking on `square`; null when nothing can take there. */
export function capture(pos: Chess, square: Square): number | null {
  const by = takers(pos, square);
  return by.length ? Math.max(...by.map((s) => captureWith(pos, s, square))) : null;
}

/** Whether the piece on `square` could be taken with a gain, were it the other side's turn. */
export function inDanger(pos: Chess, square: Square): boolean {
  const color = pos.board.getColor(square);
  return !!color && pos.board.getRole(square) !== "king" && (capture(turnTo(pos, other(color)), square) ?? 0) > 0;
}

const pieceAt = (pos: Chess, square: Square): PieceAt => {
  const p = pos.board.get(square)!;
  return { piece: p.role, square: makeSquare(square), color: p.color };
};
const worst = (pos: Chess) => (a: Square, b: Square) => WORTH[pos.board.getRole(b)!] - WORTH[pos.board.getRole(a)!];

/** Pieces of the mover's the other side could win before the move and cannot any more, because the
 *  piece that moved guards them now. The most valuable first. */
export function saved(before: Chess, after: Chess, from: Square, to: Square): PieceAt[] {
  const me = before.turn;
  return [...after.board[me]]
    .filter((s) => s !== to && after.kingAttackers(s, me, after.board.occupied).has(to) && !before.kingAttackers(s, me, before.board.occupied).has(from))
    .filter((s) => inDanger(before, s) && !inDanger(after, s))
    .sort(worst(after))
    .map((s) => pieceAt(after, s));
}

/** Pieces the one that moved threatens to win at its next move, and that could not be won before.
 *  Where it can be taken itself, only what it threatens to win beyond that: a pawn that attacks a
 *  bishop threatens it also when it can be taken, but not when the bishop itself takes it
 *  and nothing takes back. The most valuable first. */
export function threatened(before: Chess, after: Chess, to: Square): PieceAt[] {
  const me = before.turn;
  const theirs = turnTo(after, other(me));
  const risk = Math.max(0, capture(theirs, to) ?? 0);
  const again = turnTo(after, me);
  /** The attacked piece takes the one that moved, and nobody can take back. */
  const free = (s: Square) => {
    if (!takers(theirs, to).includes(s)) return false;
    const taken = theirs.clone();
    taken.play({ from: s, to });
    return !takers(taken, to).length;
  };
  return [...after.board[other(me)]]
    .filter((s) => after.board.getRole(s) !== "king" && takers(again, s).includes(to))
    .filter((s) => !free(s))
    .filter((s) => {
      const gain = captureWith(again, to, s);
      return gain > risk && gain > (before.board.getColor(s) === other(me) ? (capture(before, s) ?? 0) : 0);
    })
    .sort(worst(after))
    .map((s) => pieceAt(after, s));
}

/** Whether a pinned piece really shields something: its king, or a piece the pinning one would win
 *  once it is gone. Not when it can take the pinning piece, or leave in a way that costs nothing:
 *  with a check that has to be answered first, or by taking as much as falls behind it. */
export function holds(after: Chess, by: Square, pinned: PieceAt, to: string): boolean {
  // It simply takes the piece that pins it.
  const theirs = turnTo(after, pinned.color);
  if (takers(theirs, by).includes(parseSquare(pinned.square)!) && captureWith(theirs, parseSquare(pinned.square)!, by) >= 0) return false;
  if (to === "king") return true;
  const without = turnTo(after, other(pinned.color)).clone();
  without.board.take(parseSquare(pinned.square)!);
  const behind = [...without.board.pieces(pinned.color, to as Role)].filter((s) => takers(without, s).includes(by) && captureWith(without, by, s) > 0);
  if (!behind.length) return false;
  const from = parseSquare(pinned.square)!;
  return [...theirs.dests(from)].every((s) => {
    const next = theirs.clone();
    next.play({ from, to: s });
    // Still in between: it has not left.
    if (behind.every((x) => !next.kingAttackers(x, other(pinned.color), next.board.occupied).has(by))) return true;
    const taken = theirs.board.getRole(s);
    return behind.some((x) => takers(next, x).includes(by) && captureWith(next, by, x) > (taken ? WORTH[taken] : 0));
  });
}

/** Whether taking a guard wins material in the end: the guard itself, or what it guarded. */
export function winsGuarded(after: Chess, by: Square, guard: PieceAt, guarded: PieceAt): boolean {
  const again = turnTo(after, other(guard.color));
  const [at, then] = [parseSquare(guard.square)!, parseSquare(guarded.square)!];
  if (!takers(again, at).includes(by) || inDanger(after, by)) return false;
  if (captureWith(again, by, at) > 0) return true;
  const taken = again.clone();
  taken.play({ from: by, to: at });
  const [back] = takers(taken, at);
  if (back === undefined) return true;
  const last = taken.clone();
  last.play({ from: back, to: at });
  return WORTH[guard.piece] - WORTH[again.board.getRole(by)!] + Math.max(0, last.board.getColor(then) === guarded.color ? (capture(last, then) ?? 0) : 0) > 0;
}

/** How many squares a piece reaches: what it attacks, without its own side's pieces. */
export function reach(pos: Chess, square: Square): number {
  const piece = pos.board.get(square);
  return piece ? attacks(piece, square, pos.board.occupied).diff(pos.board[piece.color]).size() : 0;
}
