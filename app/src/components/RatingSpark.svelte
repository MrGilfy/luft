<script lang="ts">
  // The rating line above the game list: the user's rating over the last 20 rated games of one
  // pool (a platform and a time control; ratings of different pools are different scales and
  // never mixed), results as dots (filled win, hollow loss, grey draw). The pool is a switch:
  // preset to the pool played most lately; when the filters leave one pool, it follows them.
  import { signed } from "../lib/format";
  import { games } from "../lib/games.svelte";
  import { fmt, m } from "../lib/i18n";
  import PoolSwitch from "./PoolSwitch.svelte";

  const W = 180;
  const H = 30;
  const key = (l: { source: string; time_class: string }) => `${l.source}|${l.time_class}`;

  const pools = $derived(
    games.ratingLines
      .filter((l) => l.points.length >= 3)
      .map((l) => ({ key: key(l), name: `${m.games.sourceShort[l.source]} ${m.games.timeClasses[l.time_class]}`, rating: l.points[l.points.length - 1][1], games: l.games })),
  );
  const line = $derived(games.ratingLines.find((l) => key(l) === games.ratingPool && l.points.length >= 3) ?? games.ratingLines.find((l) => l.points.length >= 3) ?? null);

  const data = $derived.by(() => {
    if (!line) return null;
    const points = line.points;
    const min = Math.min(...points.map((p) => p[1])) - 4;
    const max = Math.max(...points.map((p) => p[1])) + 4;
    const x = (i: number) => 4 + (i / (points.length - 1)) * (W - 8);
    const y = (r: number) => H - 4 - ((r - min) / (max - min)) * (H - 8);
    return {
      label: fmt(m.games.formLabel, { time: m.games.timeClasses[line.time_class], site: m.games.sourceShort[line.source], n: points.length }),
      n: points.length,
      line: points.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(p[1]).toFixed(1)}`).join(" "),
      dots: points.map((p, i) => ({ cx: x(i), cy: y(p[1]), outcome: p[2] ?? "draw" })),
      last: points[points.length - 1][1],
      change: points[points.length - 1][1] - points[0][1],
    };
  });
</script>

{#if data && line}
  <div class="form">
    <!-- The pool as a switch, how many games beside it (structure instead of separators). -->
    <PoolSwitch {pools} value={key(line)} onchange={(k) => games.setRatingPool(k)} />
    <span class="dim num" aria-hidden="true">{fmt(m.games.formLast, { n: data.n })}</span>
    <svg class="spark" width={W} height={H} viewBox="0 0 {W} {H}" role="img" aria-label={data.label}>
      <path class="spark-line" d={data.line} />
      {#each data.dots as d, i (i)}<circle class="spark-dot {d.outcome}" cx={d.cx} cy={d.cy} r="2.6" />{/each}
    </svg>
    <span class="form-note num">{data.last} <span class="change {data.change >= 0 ? 'up' : 'down'}" style="font-size: var(--text-sm)">{signed(data.change)}</span></span>
  </div>
{/if}
