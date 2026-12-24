<script lang="ts">
  // Motifs tab: the puzzle themes behind the user's Mistakes, Misses and Blunders, each way
  // apart: allowed (the opponent's reply used it) or missed (the user's better move had it).
  // The last positions of one motif and way as small boards; the top five per 10 analyzed games
  // over time on one shared scale; the rest by count. Counts open their moves, a board the review.
  import { app } from "../../lib/app.svelte";
  import { shortDate } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import { insights } from "../../lib/insights.svelte";
  import type { InsightsReport, MotifSeries, MoveRef } from "../../lib/ipc";
  import { puzzles } from "../../lib/puzzles.svelte";
  import MiniBoard from "./MiniBoard.svelte";
  import { motifsSentence } from "./findings";
  import { around, cap, motifName } from "./names";
  import Choice from "../Choice.svelte";

  let { report, outdated }: { report: InsightsReport; outdated: number } = $props();
  const t = $derived(report.motifs);
  type Way = "allowed" | "missed";

  let picked = $state<string | null>(null);
  let way = $state<Way>("allowed");
  const series = $derived(t.top.find((s) => s.theme === picked) ?? t.top[0] ?? null);
  const boards = $derived(series ? (way === "allowed" ? series.allowed_boards : series.missed_boards) : []);
  const refs = $derived(series ? series[way] : []);

  function showWay(s: { theme: string }, w: Way, list: MoveRef[]) {
    insights.showMoves(fmt(m.insights.sel.motif, { theme: cap(motifName(s.theme)), way: m.insights.issue.ways[w] }), list);
  }
  function train(theme: string) {
    puzzles.train(theme);
    app.go("puzzles");
  }

  // Small multiples: one shared scale, so a motif's height compares across the five.
  const W = 240;
  const H = 92;
  const L = 22;
  const R = 6;
  const T = 6;
  const B = 18;
  const max = $derived(Math.ceil(Math.max(1, ...t.top.flatMap((s) => [...s.allowed_rate, ...s.missed_rate]))));
  const x = (i: number) => L + (t.periods.length > 1 ? (i / (t.periods.length - 1)) * (W - L - R) : (W - L - R) / 2);
  const y = (v: number) => T + (1 - v / max) * (H - T - B);
  const path = (values: number[]) => values.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");

  function periodName(ms: number): string {
    if (!t.by_quarter) return shortDate(ms);
    const d = new Date(ms);
    return fmt(m.insights.quarter, { q: Math.floor(d.getUTCMonth() / 3) + 1, yy: String(d.getUTCFullYear()).slice(2) });
  }
  const first = $derived(t.periods[0] ? periodName(t.periods[0].from) : "");
  const last = $derived(t.periods.length ? periodName(t.periods[t.periods.length - 1].from) : "");
  const all = (s: MotifSeries | { allowed: MoveRef[]; missed: MoveRef[] }) => [...s.allowed, ...s.missed];
</script>

<p class="ins-finding" class:quiet={!series}>{report.analyzed === 0 && outdated > 0 ? m.insights.update.soon : motifsSentence(report)}</p>

{#if series}
  <div class="ins-sub-head">
    <span class="label">{m.insights.inGames}</span>
    <span class="aside">{way === "allowed" ? m.insights.inGamesAllowed : m.insights.inGamesMissed}</span>
  </div>
  <div class="ins-chart-head">
    <Choice inline label={m.insights.motifLabel} options={t.top.map((s) => ({ value: s.theme, label: cap(motifName(s.theme)) }))} value={series?.theme} onchange={(v) => (picked = v)} />
    <Choice inline label={m.insights.wayLabel} options={(["allowed", "missed"] as const).map((w) => ({ value: w, label: m.insights.wayNames[w] }))} value={way} onchange={(w) => (way = w)} />
  </div>
  {#if boards.length}
    <div class="ins-mboards">
      {#each boards as b (`${b.game}:${b.ply}`)}
        <MiniBoard board={b} arrow={way === "allowed" ? "threat" : "better"} />
      {/each}
    </div>
    {#if refs.length > boards.length}
      {@const [before, after] = around(m.insights.lastOf, "n", { shown: boards.length })}
      <p class="ins-also">
        {before}<button class="ins-num" onclick={() => showWay(series, way, refs)}>{fmt(m.insights.positions, { n: refs.length })}</button>{after}
      </p>
    {/if}
  {:else}
    <p class="ins-also">{way === "allowed" ? m.insights.noneAllowed : m.insights.noneMissed}</p>
  {/if}

  <div class="ins-sub-head">
    <span class="label">{t.by_quarter ? m.insights.perQuarter : m.insights.perBlock}</span>
    <span class="ins-legend">
      <span><i class="key-line against"></i>{m.insights.legendAllowed}</span>
      <span><i class="key-line for"></i>{m.insights.legendMissed}</span>
    </span>
  </div>
  <div class="ins-motifs">
    {#each t.top as s (s.theme)}
      {@const name = cap(motifName(s.theme))}
      <div class="ins-motif">
        <h3>{name}</h3>
        <div class="tot">
          <button class="ins-num" disabled={s.allowed.length === 0} onclick={() => showWay(s, "allowed", s.allowed)}>{fmt(m.insights.allowedN, { n: s.allowed.length })}</button>
          <button class="ins-num" disabled={s.missed.length === 0} onclick={() => showWay(s, "missed", s.missed)}>{fmt(m.insights.missedN, { n: s.missed.length })}</button>
        </div>
        <svg class="ins-chart" viewBox="0 0 {W} {H}" role="img" aria-label={fmt(m.insights.motifChart, { theme: name })}>
          <line class="grid" x1={L} x2={W - R} y1={y(0)} y2={y(0)} />
          <line class="grid" x1={L} x2={W - R} y1={y(max)} y2={y(max)} />
          <text class="tick" x={L - 5} y={y(max) + 4} text-anchor="end">{Math.round(max)}</text>
          <text class="tick" x={L - 5} y={y(0) + 4} text-anchor="end">0</text>
          <text class="tick" x={x(0)} y={H - 3} text-anchor="start">{first}</text>
          {#if t.periods.length > 1}<text class="tick" x={x(t.periods.length - 1)} y={H - 3} text-anchor="end">{last}</text>{/if}
          <path class="against" d={path(s.allowed_rate)} />
          <path class="for" d={path(s.missed_rate)} />
        </svg>
        <button class="link-btn train" onclick={() => train(s.theme)}>{fmt(m.insights.issue.train, { theme: motifName(s.theme) })} →</button>
      </div>
    {/each}
  </div>
  {#if t.rest.length}
    <p class="ins-also">
      {m.insights.alsoMotifs}
      {#each t.rest as s, i (s.theme)}
        {i ? "; " : ""}{motifName(s.theme)}
        <button class="ins-num" onclick={() => insights.showMoves(fmt(m.insights.sel.motifAll, { theme: cap(motifName(s.theme)) }), all(s))}>{all(s).length}</button>
      {/each}
    </p>
  {/if}
{/if}
