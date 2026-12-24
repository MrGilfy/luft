<script lang="ts">
  // Insights: one report over the user's finished games. The period beside the title and the rest
  // behind "Filters" scope the whole page; the coverage line says how many games are analyzed and offers to analyze the rest;
  // the tabs hold the details. Every number opens the games behind it.
  import { onMount } from "svelte";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import Accuracy from "../components/insights/Accuracy.svelte";
  import Motifs from "../components/insights/Motifs.svelte";
  import Openings from "../components/insights/Openings.svelte";
  import Overview from "../components/insights/Overview.svelte";
  import Results from "../components/insights/Results.svelte";
  import Time from "../components/insights/Time.svelte";
  import UpdateLine from "../components/insights/UpdateLine.svelte";
  import { app } from "../lib/app.svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { engine } from "../lib/engine.svelte";
  import EngineMissing from "../components/EngineMissing.svelte";
  import { about } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import Choice, { type Option } from "../components/Choice.svelte";
  import { timeGroupsOf } from "../lib/games.svelte";
  import { TABS, insights, type Opponents, type Tab } from "../lib/insights.svelte";
  import type { Side } from "../lib/ipc";
  import { PERIODS } from "../lib/period";

  onMount(() => insights.start());

  const f = $derived(insights.filters);
  const data = $derived(insights.data);
  const report = $derived(data?.report ?? null);
  const options = $derived(data?.options ?? null);
  /** Never analyzed; games with an earlier rating have a line of their own. */
  const outdated = $derived(data?.outdated.games ?? 0);
  const rest = $derived(report ? report.games - report.analyzed - outdated : 0);

  /** From the half-moves left and the measured time per half-move of a first analysis. */
  const estimate = $derived(data?.ms_per_ply ? about((data.rest_plies * data.ms_per_ply) / 1000) : null);
  /** While the background analysis runs, the time left from its measured speed. */
  const running = $derived(analysis.status.state === "running" && !analysis.status.held && analysis.status.queued > 0 && (data?.rest_waiting ?? false));

  type Row = { key: "sources" | "times" | "colors" | "opponents"; label: string; title?: string; options: Option<string>[] };
  /** The filter rows, one below the other: only what there are games for, and a row with a
   *  single choice is left out (as in Review). */
  const rows = $derived.by((): Row[] => {
    if (!options) return [];
    return [
      { key: "sources" as const, label: m.insights.platform, options: options.sources.map((s) => ({ value: s, label: m.games.sources[s] })) },
      { key: "times" as const, label: m.insights.timeControl, options: timeGroupsOf(options.time_classes).map((t) => ({ value: t, label: m.games.timeClasses[t] })) },
      { key: "colors" as const, label: m.insights.color, options: (["white", "black"] as Side[]).map((s) => ({ value: s, label: m.games.sides[s] })) },
      ...(options.computers
        ? [{ key: "opponents" as const, label: m.insights.opponents, title: m.insights.computersTitle, options: [{ value: "all", label: m.choice.all }, { value: "people", label: m.insights.people }, { value: "computers", label: m.insights.computers }] }]
        : []),
    ].filter((r) => r.options.length > 1);
  });
  const periodOptions = PERIODS.map((p) => ({ value: p, label: m.choice.periods[p] }));

  /** Only the period is always there; the rest sits behind "Filters", as in the list of games. */
  let popover = $state(false);
  let filterButton = $state<HTMLButtonElement>();
  const count = $derived([f.sources.length, f.times.length, f.colors.length, f.opponents === "people" ? 0 : 1].filter(Boolean).length);
  function resetFilters() {
    insights.setFilters((x) => {
      x.sources = [];
      x.times = [];
      x.colors = [];
      x.opponents = "people";
    });
  }

  function onTabKey(e: KeyboardEvent) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const i = TABS.indexOf(insights.tab);
    const next = TABS[(i + (e.key === "ArrowRight" ? 1 : TABS.length - 1)) % TABS.length];
    insights.setTab(next);
    document.getElementById(`ins-tab-${next}`)?.focus();
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key !== "Escape" || !popover) return;
    popover = false;
    filterButton?.focus();
  }}
/>

<section class="ins" aria-label={m.insights.title}>
  <div class="ins-wrap">
    <header class="ins-head">
      <div class="ins-bar">
        <h1>{m.insights.title}</h1>
        {#if options && options.sources.length}
          <Choice inline label={m.choice.period} options={periodOptions} value={f.period} onchange={(v) => insights.setFilters((x) => (x.period = v))} />
          {#if rows.length}
            <button class="btn md filter-btn" aria-expanded={popover} aria-haspopup="dialog" bind:this={filterButton} onclick={() => (popover = !popover)}>
              <SlidersHorizontal size={18} strokeWidth={1.9} aria-hidden="true" />{m.games.filters}
              {#if count > 0}<span class="badge-count" aria-label={fmt(m.games.filtersActive, { n: count })}>{count}</span>{/if}
            </button>
          {/if}
          {#if popover}
            <div class="popover ins-pop" role="dialog" aria-label={m.games.filters}>
              <div class="crows" role="group" aria-label={m.insights.filtersLabel}>
                {#each rows as row (row.key)}
                  <div class="crow">
                    <span class="lab">{row.label}</span>
                    <div class="ctl" title={row.title}>
                      {#if row.key === "opponents"}
                        <Choice label={row.label} options={row.options} value={f.opponents} onchange={(v) => insights.setFilters((x) => (x.opponents = v as Opponents))} />
                      {:else}
                        {@const key = row.key}
                        <Choice multi label={row.label} options={row.options} values={f[key] as string[]} onchangeall={(v) => insights.setFilters((x) => ((x[key] as string[]) = v))} />
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
              <div class="pop-foot">
                <button class="link-btn" onclick={resetFilters}>{m.games.reset}</button>
                <button class="btn sm" onclick={() => (popover = false)}>{m.games.done}</button>
              </div>
            </div>
          {/if}
        {/if}
      </div>
      {#if f.period === "custom"}
        <div class="ins-dates">
          <input class="field" type="date" aria-label={m.choice.from} value={f.from} onchange={(e) => insights.setFilters((x) => (x.from = e.currentTarget.value))} />
          <span>{m.choice.dateTo}</span>
          <input class="field" type="date" aria-label={m.choice.to} value={f.to} onchange={(e) => insights.setFilters((x) => (x.to = e.currentTarget.value))} />
        </div>
      {/if}
      {#if report && report.games > 0}
        <p class="ins-coverage">
          <span><b class="num">{report.games.toLocaleString("en-GB")}</b> {fmt(m.insights.games, { n: report.games })}</span>
          <!-- With games still on the earlier rating, their line says what the numbers rest on. -->
          {#if outdated === 0}<span><b class="num">{report.analyzed.toLocaleString("en-GB")}</b> {m.insights.analyzed}</span>{/if}
          {#if rest > 0 && running}
            <span class="ins-running">
              {m.insights.analyzingNoTime}{#if analysis.status.remaining_s !== null}<span class="dim">{fmt(m.time.left, { time: about(analysis.status.remaining_s) })}</span>{/if}
            </span>
            {#if outdated === 0}<span class="note">{m.insights.restNote}</span>{/if}
          {:else if rest > 0 && engine.missing}
            <span class="note">{m.insights.restNote}</span>
          {:else if rest > 0}
            <button class="btn sm" title={m.insights.analyzeTitle} onclick={() => insights.analyzeRest()}>
              {fmt(rest === 1 ? m.insights.analyzeRestOne : m.insights.analyzeRest, { n: rest.toLocaleString("en-GB") })}{#if estimate}, {estimate}{/if}
            </button>
            {#if outdated === 0}<span class="note">{m.insights.restNote}</span>{/if}
          {:else if outdated === 0}
            <span class="note">{m.insights.allNote}</span>
          {/if}
        </p>
        {#if data && outdated > 0}
          <UpdateLine analyzed={report.analyzed} outdated={data.outdated} timed={!(rest > 0 && running)} />
        {/if}
        {#if rest + outdated > 0 && engine.missing}
          <div class="ins-engine"><EngineMissing lead={m.engine.missing.insights} /></div>
        {/if}
        {#if insights.requested !== null}
          <p class="ins-coverage note" role="status">
            {insights.requested > 0 ? fmt(m.insights.requested, { n: insights.requested }) : m.insights.requestedNone}
          </p>
        {/if}
      {/if}
    </header>

    {#if insights.error}
      <div class="no-match" role="alert"><p>{fmt(m.insights.loadError, { error: insights.error })}</p></div>
    {:else if options && options.sources.length === 0}
      <div class="page-empty">
        <h2>{m.insights.emptyTitle}</h2>
        <p>{m.insights.emptyBody}</p>
        <div><button class="btn md primary" onclick={() => app.go("review")}>{m.nav.review}</button></div>
      </div>
    {:else if report && report.games === 0}
      <div class="no-match"><p>{m.insights.noGames}</p></div>
    {:else if report}
      <div class="tabs ins-tabs" role="tablist" aria-label={m.insights.tabsLabel} tabindex="-1" onkeydown={onTabKey}>
        {#each TABS as t (t)}
          <button
            role="tab"
            id="ins-tab-{t}"
            aria-selected={insights.tab === t}
            aria-controls="ins-panel"
            tabindex={insights.tab === t ? 0 : -1}
            onclick={() => insights.setTab(t as Tab)}>{m.insights.tabs[t]}</button>
        {/each}
      </div>
      <div class="ins-panel" id="ins-panel" role="tabpanel" aria-labelledby="ins-tab-{insights.tab}" class:loading={insights.loading}>
        {#if insights.tab === "overview"}
          <Overview {report} {outdated} />
        {:else if insights.tab === "accuracy"}
          <Accuracy {report} {outdated} />
        {:else if insights.tab === "results"}
          <Results {report} />
        {:else if insights.tab === "openings"}
          <Openings {report} />
        {:else if insights.tab === "time"}
          <Time {report} />
        {:else}
          <Motifs {report} {outdated} />
        {/if}
      </div>
    {/if}
  </div>
</section>
