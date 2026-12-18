// The opening explorer's numbers (docs/opening-explorer-plan.md): the bands in order, a move's
// share and its White / draw / Black split, and short game counts.

import type { ExplorerBand, ExplorerRow } from "./ipc";

export const BANDS: ExplorerBand[] = ["under-1000", "1000-1400", "1400-1800", "1800-2200", "2200-up"];

export function games(r: Pick<ExplorerRow, "white" | "draws" | "black">): number {
  return r.white + r.draws + r.black;
}

/** White wins, draws and Black wins in whole percent that add up to 100 (largest remainder). */
export function wdl(r: Pick<ExplorerRow, "white" | "draws" | "black">): [number, number, number] {
  const n = games(r);
  if (n === 0) return [0, 0, 0];
  const exact = [r.white, r.draws, r.black].map((x) => (100 * x) / n);
  const out = exact.map(Math.floor) as [number, number, number];
  const order = [0, 1, 2].sort((a, b) => exact[b] - Math.floor(exact[b]) - (exact[a] - Math.floor(exact[a])));
  for (let i = 0, left = 100 - out[0] - out[1] - out[2]; i < left; i++) out[order[i]]++;
  return out;
}

/** A move's share of the games from the position, in whole percent; "<1" below half a percent. */
export function share(r: Pick<ExplorerRow, "white" | "draws" | "black">, total: number): string {
  const p = total > 0 ? (100 * games(r)) / total : 0;
  return p < 0.5 ? "<1" : String(Math.round(p));
}

/** A game count in a narrow column: 940, 1.2k, 36k, 1.4M. */
export function compact(n: number): string {
  if (n < 1000) return String(n);
  if (n < 10_000) return (n / 1000).toFixed(1).replace(/\.0$/, "") + "k";
  if (n < 1_000_000) return Math.round(n / 1000) + "k";
  return (n / 1_000_000).toFixed(1).replace(/\.0$/, "") + "M";
}
