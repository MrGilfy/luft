// Layout of the move dots on the evaluation graph.

/**
 * Spreads points along x so that neighbors are at least `gap` apart: runs of points closer than
 * `gap` are laid out evenly around their mean, never left of the previous run and inside
 * [min, max]. Input sorted by x; returns the new x of each point in the same order.
 */
export function spread(xs: number[], gap: number, min: number, max: number): number[] {
  const groups: number[][] = [];
  for (const x of xs) {
    const g = groups.at(-1);
    if (g && x - (g.at(-1) ?? -Infinity) < gap) g.push(x);
    else groups.push([x]);
  }
  const out: number[] = [];
  let floor = min;
  for (const g of groups) {
    const mean = g.reduce((t, x) => t + x, 0) / g.length;
    let start = Math.max(mean - ((g.length - 1) * gap) / 2, floor);
    start = Math.max(min, Math.min(start, max - (g.length - 1) * gap));
    g.forEach((_, i) => out.push(start + i * gap));
    floor = start + g.length * gap;
  }
  // A run pushed right can reach the next one: repeat until no two are closer than gap.
  for (let i = 1; i < out.length; i++) if (out[i] < out[i - 1] + gap) out[i] = out[i - 1] + gap;
  return out;
}
