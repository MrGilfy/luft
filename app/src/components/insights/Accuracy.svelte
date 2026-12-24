<script lang="ts">
  // Accuracy tab: every analyzed game as a dot, one step per game (dates bunch up and leave gaps;
  // the games are what counts), with the mean of the last 10 in the accent; a switch for the
  // whole game or one phase. Below, each phase as its mean, every game as a tick and the mean's
  // 95 % range as a band. A dot opens the game's review; a count opens the games.
  import { app } from "../../lib/app.svelte";
  import { endgames } from "../../lib/endgames.svelte";
  import { shortDate } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import { insights, sample } from "../../lib/insights.svelte";
  import { puzzles } from "../../lib/puzzles.svelte";
  import type { AccuracyPoint, InsightsReport } from "../../lib/ipc";
  import { accuracySentence } from "./findings";
  import { acc1, gamesCount } from "./names";
  import Choice from "../Choice.svelte";

  let { report, outdated }: { report: InsightsReport; outdated: number } = $props();

  /** The endgames row leads to the positions from your games. */
  function practiseEndgames() {
    puzzles.setCategory("endgames");
    endgames.openYours();
    app.go("puzzles");
  }
  const a = $derived(report.accuracy);
  type View = "game" | "opening" | "middlegame" | "endgame";
  const VIEWS: View[] = ["game", "opening", "middlegame", "endgame"];

  const W = 760;
  const H = 230;
  const L = 34;
  const R = 92;
  const T = 10;
  const B = 26;
  const WINDOW = 10;

  const chart = $derived.by(() => {
    const view = insights.accuracyView;
    const pts = a.games.map((g) => ({ g, v: g[view] })).filter((p): p is { g: AccuracyPoint; v: number } => p.v !== null);
    if (pts.length === 0) return null;
    const lo = Math.min(30, Math.floor(Math.min(...pts.map((p) => p.v)) / 10) * 10);
    const x = (i: number) => L + (pts.length === 1 ? 0.5 : i / (pts.length - 1)) * (W - L - R);
    const y = (v: number) => T + (1 - (v - lo) / (100 - lo)) * (H - T - B);
    const grid: { y: number; v: number }[] = [];
    for (let v = 100; v >= lo; v -= 20) grid.push({ y: y(v), v });
    // Dates under five evenly spaced games.
    const marks = pts.length < 2 ? [0] : [0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(f * (pts.length - 1)));
    const dates = [...new Set(marks)].map((i, k, all) => ({
      x: x(i),
      text: shortDate(pts[i].g.played_at),
      anchor: k === 0 ? "start" : k === all.length - 1 ? "end" : "middle",
    }));
    // The running mean starts once 5 games are in the window.
    let d = "";
    let end: { x: number; y: number; v: number } | null = null;
    pts.forEach((_, i) => {
      if (i < 4) return;
      const win = pts.slice(Math.max(0, i - WINDOW + 1), i + 1);
      const mean = win.reduce((s, p) => s + p.v, 0) / win.length;
      d += `${d ? "L" : "M"}${x(i).toFixed(1)},${y(mean).toFixed(1)}`;
      end = { x: x(i), y: y(mean), v: mean };
    });
    return { dots: pts.map((p, i) => ({ ...p, x: x(i), y: y(p.v) })), grid, dates, d, end: end as { x: number; y: number; v: number } | null };
  });

  // The strips run from 20 to 100.
  const sx = (v: number) => `${Math.max(0, Math.min(100, ((v - 20) / 80) * 100))}%`;
  const sw = (lo: number, hi: number) => `${Math.max(0.5, Math.min(100, ((hi - 20) / 80) * 100) - Math.max(0, ((lo - 20) / 80) * 100))}%`;

  const dotTitle = (p: { g: AccuracyPoint; v: number }) => fmt(m.insights.dotTitle, { date: shortDate(p.g.played_at), opponent: p.g.opponent, accuracy: acc1(p.v) });
</script>

{#if a.games.length === 0}
  <p class="ins-also">{outdated > 0 ? m.insights.update.soon : m.insights.noAnalyzed}</p>
{:else}
  <p class="ins-finding" class:quiet={!report.findings.accuracy}>{accuracySentence(report)}</p>
  <div class="ins-sub-head">
    <span class="label">{m.insights.overTime}</span>
    <span class="aside">{fmt(m.insights.overTimeAside, { n: a.games.length })}</span>
  </div>
  <div class="ins-chart-head">
    <Choice inline label={m.insights.viewLabel} options={VIEWS.map((v) => ({ value: v, label: m.insights.views[v] }))} value={insights.accuracyView} onchange={(v) => (insights.accuracyView = v)} />
    <span class="ins-legend">
      <span><i class="key-dot"></i>{m.insights.legendGame}</span>
      <span><i class="key-line"></i>{m.insights.legendMean}</span>
    </span>
  </div>
  {#if chart}
    <svg class="ins-chart" viewBox="0 0 {W} {H}" role="img" aria-label={m.insights.accuracyChart}>
      {#each chart.grid as g (g.v)}
        <line class="grid" x1={L} x2={W - R + 8} y1={g.y} y2={g.y} />
        <text class="tick" x={L - 8} y={g.y + 4} text-anchor="end">{g.v}</text>
      {/each}
      {#each chart.dates as t (t.x)}
        <text class="tick" x={t.x} y={H - 6} text-anchor={t.anchor}>{t.text}</text>
      {/each}
      {#each chart.dots as p (p.g.id)}
        <g role="button" tabindex="-1" aria-label={dotTitle(p)} onclick={() => app.openReview(p.g.id)} onkeydown={(e) => e.key === "Enter" && app.openReview(p.g.id)}>
          <title>{dotTitle(p)}</title>
          <circle class="hit" cx={p.x} cy={p.y} r="8" />
          <circle class="pt" cx={p.x} cy={p.y} r="3.5" />
        </g>
      {/each}
      {#if chart.end}
        <path class="curve" d={chart.d} />
        <circle class="end" cx={chart.end.x} cy={chart.end.y} r="5" />
        <text class="end-label" x={chart.end.x + 10} y={chart.end.y + 4}>{acc1(chart.end.v)}</text>
        <text class="end-sub" x={chart.end.x + 10} y={chart.end.y + 19}>{m.insights.last10}</text>
      {/if}
    </svg>
  {:else}
    <p class="ins-also">{m.insights.noPhase}</p>
  {/if}

  <div class="ins-sub-head">
    <span class="label">{m.insights.byPhase}</span>
    <span class="aside">{m.insights.byPhaseAside}</span>
  </div>
  <div class="ins-phases">
    {#each a.phases as p (p.phase)}
      {@const kind = p.mean ? sample(p.mean.n) : "counts"}
      {@const name = m.insights.phaseNames[p.phase]}
      <span class="ph">{name}</span>
      {#if p.mean}
        <span class="big num" class:faint={kind !== "ok"}>{kind === "counts" ? "—" : acc1(p.mean.mean)}</span>
        <svg class="ins-strip" width="100%" height="28" aria-hidden="true">
          <line class="base" x1="0" x2="100%" y1="14" y2="14" />
          {#if kind === "ok"}<rect class="band" x={sx(p.mean.low)} y="3" width={sw(p.mean.low, p.mean.high)} height="22" rx="3" />{/if}
          {#each p.values as v, i (i)}<line class="tk" x1={sx(v)} x2={sx(v)} y1="7" y2="21" />{/each}
          {#if kind !== "counts"}<line class="m" class:few={kind === "few"} x1={sx(p.mean.mean)} x2={sx(p.mean.mean)} y1="1" y2="27" />{/if}
        </svg>
        <span class="n">
          <button class="ins-num" onclick={() => insights.show(fmt(m.insights.sel.phase, { phase: name.toLowerCase() }), p.ids)}>{gamesCount(p.mean.n)}</button>
          {#if kind === "few"}<span class="ins-tag">{m.insights.fewGames}</span>{/if}
        </span>
      {:else}
        <span class="big faint">—</span><span></span><span class="n">{m.insights.noPhase}</span>
      {/if}
    {/each}
    <span></span><span></span>
    <div class="ins-axis" aria-hidden="true"><span>20</span><span>60</span><span>100</span></div>
    <span></span>
  </div>
  <button class="link-btn train" onclick={practiseEndgames}>{m.insights.practiseEndgames} →</button>
  <p class="ins-note">{fmt(m.insights.phaseNote, { n: a.decided_moves.toLocaleString("en-GB"), total: (a.open_moves + a.decided_moves).toLocaleString("en-GB") })}</p>
{/if}
