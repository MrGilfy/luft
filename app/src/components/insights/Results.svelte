<script lang="ts">
  // Results tab: the rating per pool (pools under 10 games in one line), the score by color,
  // time control and opponent strength, and how games end. Every row opens its games.
  import { timeControl } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import { insights } from "../../lib/insights.svelte";
  import type { InsightGroup, InsightsReport } from "../../lib/ipc";
  import RatingCurve from "./RatingCurve.svelte";
  import Score from "./Score.svelte";
  import Wdl from "./Wdl.svelte";
  import { gamesCount, poolName } from "./names";
  import { resultsSentence } from "./findings";

  let { report }: { report: InsightsReport } = $props();
  const r = $derived(report.results);
  const curves = $derived(report.overview.pools.filter((p) => p.ids.length >= 10));
  const small = $derived(report.overview.pools.filter((p) => p.ids.length < 10));
  const total = (g: InsightGroup) => g.tally.won + g.tally.drawn + g.tally.lost;
  const controls = (list: [number, number][]) =>
    list.map(([base, inc]) => timeControl({ base_s: base, increment_s: inc, days_per_turn: null, time_control: null })).join(", ");

  type Row = { name: string; sub?: string; group: InsightGroup; label: string };
  const sections = $derived<{ title: string; rows: Row[] }[]>([
    {
      title: m.insights.groups.color,
      rows: r.colors.map((g) => {
        const side = m.games.sides[g.key as "white" | "black"];
        return { name: side, group: g, label: fmt(m.insights.sel.color, { color: side }) };
      }),
    },
    {
      title: m.insights.groups.time,
      rows: r.time_classes.map((t) => {
        const name = m.games.timeClasses[t.group.key as keyof typeof m.games.timeClasses];
        return { name, sub: controls(t.controls), group: t.group, label: fmt(m.insights.sel.time, { time: name }) };
      }),
    },
    {
      title: m.insights.groups.strength,
      // Only the strengths that occur.
      rows: r.strength.filter((g) => g.ids.length > 0).map((g) => {
        const name = m.insights.strength[g.key as keyof typeof m.insights.strength];
        return { name, group: g, label: fmt(m.insights.sel.strength, { strength: name.toLowerCase() }) };
      }),
    },
  ]);

  const endings = $derived([
    { title: m.insights.wonBy, outcome: m.games.outcomes.win, list: r.won_by },
    { title: m.insights.lostBy, outcome: m.games.outcomes.loss, list: r.lost_by },
    { title: m.insights.drawnBy, outcome: m.games.outcomes.draw, list: r.drawn_by },
  ]);
  const endingName = (key: string) => m.insights.endingNames[key as keyof typeof m.insights.endingNames] ?? key;

  const sentence = $derived(resultsSentence(report));

  function open(row: Row) {
    insights.show(row.label, row.group.ids);
  }
</script>

{#if sentence}<p class="ins-finding" class:quiet={!report.findings.results}>{sentence}</p>{/if}
<div class="ins-sub-head"><span class="label">{m.insights.rating}</span><span class="aside">{m.insights.ratingAside}</span></div>
<div class="ins-pools">
  {#each curves as pool (poolName(pool))}
    <div>
      <div class="ins-pool-name">{poolName(pool, " ")} <button class="ins-num faint" onclick={() => insights.show(poolName(pool), pool.ids)}>{gamesCount(pool.ids.length)}</button></div>
      <RatingCurve {pool} label={`${m.insights.rating} ${poolName(pool)}`} />
    </div>
  {/each}
</div>
{#if small.length}
  <p class="ins-also">
    {fmt(m.insights.smallPools, { pools: "\u0000" }).split("\u0000")[0]}{#each small as pool, i (poolName(pool))}{i ? "; " : ""}{poolName(pool, " ")},
      <button class="ins-num" onclick={() => insights.show(poolName(pool), pool.ids)}>{gamesCount(pool.ids.length)}</button>{/each}{fmt(m.insights.smallPools, { pools: "\u0000" }).split("\u0000")[1]}
  </p>
{:else if curves.length === 0}
  <p class="ins-also">{m.insights.noRated}</p>
{/if}

<div class="ins-sub-head">
  <span class="label">{m.insights.score}</span>
  <span class="ins-legend">
    <span><i class="key won"></i>{m.insights.legend.won}</span><span><i class="key drawn"></i>{m.insights.legend.drawn}</span><span><i class="key lost"></i>{m.insights.legend.lost}</span>
    <span>{m.insights.legend.range}</span>
  </span>
</div>
<table class="ins-table">
  <thead><tr><th></th><th class="r">{m.insights.heads.games}</th><th>{m.insights.heads.wdl}</th><th>{m.insights.heads.score}</th></tr></thead>
  <tbody>
    {#each sections.filter((x) => x.rows.length > 0) as section (section.title)}
      <tr class="group"><td colspan="4">{section.title}</td></tr>
      {#each section.rows as row (row.group.key)}
        <tr class="row" class:empty={total(row.group) === 0} tabindex={total(row.group) ? 0 : -1} onclick={() => open(row)} onkeydown={(e) => e.key === "Enter" && open(row)}>
          <td class="name">{row.name}{#if row.sub}<span class="sub">{row.sub}</span>{/if}</td>
          <td class="n r num">{total(row.group)}</td>
          <td>{#if total(row.group)}<Wdl tally={row.group.tally} width={100} />{/if}</td>
          <td class="score">{#if total(row.group)}<Score tally={row.group.tally} />{:else}<span class="faint">{m.insights.noGamesRow}</span>{/if}</td>
        </tr>
      {/each}
    {/each}
  </tbody>
</table>

<div class="ins-sub-head"><span class="label">{m.insights.endings}</span></div>
<div class="ins-endings">
  {#each endings as e (e.title)}
    <div>
      <span class="label">{e.title}</span>
      <ul>
        {#each e.list as g (g.key)}
          <li><span>{endingName(g.key)}</span><button class="ins-num num" onclick={() => insights.show(fmt(m.insights.sel.ending, { outcome: e.outcome, ending: endingName(g.key).toLowerCase() }), g.ids)}>{g.ids.length}</button></li>
        {:else}
          <li class="faint">{m.insights.none}</li>
        {/each}
      </ul>
    </div>
  {/each}
</div>
