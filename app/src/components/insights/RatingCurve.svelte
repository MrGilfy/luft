<script lang="ts">
  // One pool's rating after each game, one step per game (dates bunch up and leave gaps; the
  // games are what moves a rating), with a hairline grid, dates under five evenly spaced games,
  // and the current rating and its change at the end of the line. A provisional start (the
  // first games of a new rating, big jumps) is drawn dashed and faint, and the axis fits the
  // settled rest, so a few early games do not squash the curve; what falls below is cut off.
  import { shortDate, signed } from "../../lib/format";
  import { m } from "../../lib/i18n";
  import type { RatingPool } from "../../lib/ipc";

  let { pool, label }: { pool: RatingPool; label: string } = $props();
  const W = 760;
  const H = 110;
  const L = 40;
  const R = 92;
  const T = 8;
  const B = 20;
  const id = $props.id();

  const chart = $derived.by(() => {
    const pts = pool.points;
    // The provisional part counts only with enough settled games after it.
    const cut = pool.provisional > 0 && pts.length - pool.provisional >= 5 ? pool.provisional : 0;
    const settled = pts.slice(cut);
    const rs = settled.map((p) => p[1]);
    const lo = Math.floor((Math.min(...rs) - 10) / 50) * 50;
    const hi = Math.ceil((Math.max(...rs) + 10) / 50) * 50;
    const step = hi - lo > 300 ? 100 : 50;
    const x = (i: number) => L + (i / Math.max(1, pts.length - 1)) * (W - L - R);
    const y = (v: number) => T + (1 - (v - lo) / (hi - lo)) * (H - T - B);
    /** The points from index `from` on, at their place among all games. */
    const path = (list: [number, number][], from: number) => list.map(([, r], i) => `${i ? "L" : "M"}${x(from + i).toFixed(1)},${y(r).toFixed(1)}`).join("");
    const grid: { y: number; v: number }[] = [];
    for (let v = lo; v <= hi; v += step) grid.push({ y: y(v), v });
    const last = pts[pts.length - 1];
    const from = settled[0];
    const marks = [...new Set([0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(f * (pts.length - 1))))];
    return {
      grid,
      early: cut ? path(pts.slice(0, cut + 1), 0) : null,
      earlyX: x(0),
      d: path(settled, cut),
      end: { x: x(pts.length - 1), y: y(last[1]), rating: last[1], change: last[1] - from[1] },
      dates: marks.map((i, k) => ({ x: x(i), text: shortDate(pts[i][0]), anchor: k === 0 ? "start" : k === marks.length - 1 ? "end" : "middle" })),
    };
  });
</script>

<svg class="ins-chart" viewBox="0 0 {W} {H}" role="img" aria-label={label}>
  <defs>
    <clipPath id="plot-{id}"><rect x={L - 6} y={T - 6} width={W - L - R + 12} height={H - T - B + 12} /></clipPath>
  </defs>
  {#each chart.grid as g (g.v)}
    <line class="grid" x1={L} x2={W - R + 8} y1={g.y} y2={g.y} />
    <text class="tick" x={L - 8} y={g.y + 4} text-anchor="end">{g.v}</text>
  {/each}
  {#each chart.dates as t (t.x)}
    <text class="tick" x={t.x} y={H - 4} text-anchor={t.anchor}>{t.text}</text>
  {/each}
  {#if chart.early}
    <path class="curve early" d={chart.early} clip-path="url(#plot-{id})" />
    <text class="tick early-label" x={chart.earlyX + 4} y={T + 10}>{m.insights.provisional}</text>
  {/if}
  <path class="curve" d={chart.d} clip-path="url(#plot-{id})" />
  <circle class="end" cx={chart.end.x} cy={chart.end.y} r="5" />
  <text class="end-label" x={chart.end.x + 10} y={chart.end.y + 4}>{chart.end.rating}</text>
  <text class="end-sub" x={chart.end.x + 10} y={chart.end.y + 19}>{signed(chart.end.change)}</text>
</svg>
