// Evaluation display: winning chances as Lichess documents them (rating-independent), used for
// the eval bar and the live engine. The expected-points model of the review is separate.

import { m } from "../i18n";

/** `ended`: the position is checkmate (value ±1 still tells who won, for the bar and graph). */
export type Score = { kind: "cp" | "mate"; value: number; ended?: boolean };

/** Winning chances in [-1, 1] from White's point of view. */
export function winningChances(score: Score): number {
  const cp =
    score.kind === "mate"
      ? (21 - Math.min(10, Math.abs(score.value))) * 100 * Math.sign(score.value || 1)
      : Math.max(-1000, Math.min(1000, score.value));
  return 2 / (1 + Math.exp(-0.00368208 * cp)) - 1;
}

/**
 * Short form for the narrow eval bar: whole pawns from 10 upward ("+11"), mates without the
 * sign ("#5"; the bar's side shows who mates).
 */
export function formatScoreShort(score: Score): string {
  if (score.kind === "mate") return score.ended ? "#" : `#${Math.abs(score.value)}`;
  const pawns = score.value / 100;
  if (Math.abs(pawns) < 9.95) return formatScore(score);
  return `${pawns > 0 ? "+" : "−"}${Math.min(99, Math.round(Math.abs(pawns)))}`;
}

/** `+0.4`, `−3.1`, `#5`, `#−3` (White's point of view); the mate itself reads "Mate". */
export function formatScore(score: Score): string {
  if (score.kind === "mate" && score.ended) return m.review.mateDone;
  if (score.kind === "mate") return score.value < 0 ? `#−${-score.value}` : `#${score.value}`;
  const pawns = score.value / 100;
  const text = Math.abs(pawns).toFixed(1);
  return pawns > 0.04 ? `+${text}` : pawns < -0.04 ? `−${text}` : "0.0";
}
