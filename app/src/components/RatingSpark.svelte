<script lang="ts">
  // Form curve: the user's rating over the last games of their most played rating pool among
  // the loaded games, results as dots (filled win, hollow loss, grey draw).
  import { signed } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import type { GameRow } from "../lib/ipc";

  let { rows }: { rows: GameRow[] } = $props();
  const W = 180;
  const H = 30;

  const data = $derived.by(() => {
    const mine = rows.filter((r) => r.user_color && r.rated === true && r.source !== "pgn" && r.time_class);
    if (mine.length < 3) return null;
    const counts = new Map<string, number>();
    for (const r of mine.slice(0, 60)) counts.set(`${r.source}|${r.time_class}`, (counts.get(`${r.source}|${r.time_class}`) ?? 0) + 1);
    const pool = [...counts.entries()].sort((a, b) => b[1] - a[1])[0][0];
    const [source, timeClass] = pool.split("|") as [GameRow["source"], NonNullable<GameRow["time_class"]>];
    const games = mine.filter((r) => r.source === source && r.time_class === timeClass).slice(0, 20).reverse();
    const points = games
      .map((r) => {
        const p = r.user_color === "white" ? r.white : r.black;
        return { rating: p.rating_after ?? p.rating_before, outcome: r.outcome };
      })
      .filter((p): p is { rating: number; outcome: GameRow["outcome"] } => p.rating !== null);
    if (points.length < 3) return null;
    const min = Math.min(...points.map((p) => p.rating)) - 4;
    const max = Math.max(...points.map((p) => p.rating)) + 4;
    const x = (i: number) => 4 + (i / (points.length - 1)) * (W - 8);
    const y = (r: number) => H - 4 - ((r - min) / (max - min)) * (H - 8);
    return {
      label: fmt(m.games.formLabel, { time: m.games.timeClasses[timeClass], site: m.games.sourceShort[source], n: points.length }),
      time: m.games.timeClasses[timeClass],
      source,
      n: points.length,
      line: points.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(p.rating).toFixed(1)}`).join(" "),
      dots: points.map((p, i) => ({ cx: x(i), cy: y(p.rating), outcome: p.outcome ?? "draw" })),
      last: points[points.length - 1].rating,
      change: points[points.length - 1].rating - points[0].rating,
    };
  });
</script>

{#if data}
  <div class="form" aria-label={data.label}>
    <!-- The rating pool as a chip, how many games beside it (structure instead of separators). -->
    <span class="cat" aria-hidden="true"><span class="src">{data.source === "lichess" ? "L" : "C"}</span>{data.time}</span>
    <span class="dim num" aria-hidden="true">{fmt(m.games.formLast, { n: data.n })}</span>
    <svg class="spark" width={W} height={H} viewBox="0 0 {W} {H}" aria-hidden="true">
      <path class="spark-line" d={data.line} />
      {#each data.dots as d, i (i)}<circle class="spark-dot {d.outcome}" cx={d.cx} cy={d.cy} r="2.6" />{/each}
    </svg>
    <span class="form-note num">{data.last} <span class="change {data.change >= 0 ? 'up' : 'down'}" style="font-size: var(--text-sm)">{signed(data.change)}</span></span>
  </div>
{/if}
