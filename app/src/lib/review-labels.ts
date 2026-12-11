// Move numbers and labels for the review panel ("9. Ne5", "9… Nxc2+"), from the game's start
// position (which may have Black to move or a later move number).

import { formatScore } from "./board/eval";
import { m } from "./i18n";
import type { Side } from "./ipc";
import { review, type Node } from "./review.svelte";

function startsBlack(): boolean {
  return review.root?.fen.split(" ")[1] === "b";
}

/** Whether the move at `ply` was White's. */
export function whiteMoved(ply: number): boolean {
  return (ply % 2 === 1) !== startsBlack();
}

/** Full move number of the move at `ply` (1 = first move). */
export function moveNumberOf(ply: number): number {
  const startNo = Number(review.root?.fen.split(" ")[5]) || 1;
  return startNo + Math.floor((ply - 1 + (startsBlack() ? 1 : 0)) / 2);
}

/** "9. Ne5" or "9… Nxc2+". */
export function plyLabel(ply: number, san: string): string {
  return `${moveNumberOf(ply)}${whiteMoved(ply) ? "." : "…"} ${san}`;
}

export function moveLabel(n: Node | null | undefined): string {
  if (!n || !n.san || !review.root) return m.review.start;
  return plyLabel(n.ply, n.san);
}

/** Labels of a line of moves starting after `fromPly`: the first move and every White move
 *  carry their number ("9… Nxc2+ 10. Kd1 Nxa1"). */
export function lineLabels(fromPly: number, sans: string[]): string[] {
  return sans.map((san, k) => {
    const ply = fromPly + 1 + k;
    return k === 0 || whiteMoved(ply) ? plyLabel(ply, san) : san;
  });
}

/** "You" for the user's side, the player's name otherwise. */
export function sideName(side: Side): string {
  const g = review.detail?.game;
  if (!g) return "";
  return g.user_color === side ? m.review.you : g[side].name;
}

/** "+0.5 → −7.2": evaluation before and after a move of the game. */
export function evalChange(n: Node): { before: string; after: string } | null {
  const before = n.parent ? review.evalAt(n.parent) : null;
  const after = review.evalAt(n);
  return before && after ? { before: formatScore(before), after: formatScore(after) } : null;
}
