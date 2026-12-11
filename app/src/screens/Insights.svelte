<script lang="ts">
  // Insights: one report over the user's finished games. A filter row scopes the whole
  // page; the coverage line says how many games are analyzed and offers to analyze the rest;
  // the tabs hold the details. Every number opens the games behind it.
  import { onMount } from "svelte";
  import Accuracy from "../components/insights/Accuracy.svelte";
  import Motifs from "../components/insights/Motifs.svelte";
  import Openings from "../components/insights/Openings.svelte";
  import Overview from "../components/insights/Overview.svelte";
  import Results from "../components/insights/Results.svelte";
  import Time from "../components/insights/Time.svelte";
  import { app } from "../lib/app.svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { engine } from "../lib/engine.svelte";
  import EngineMissing from "../components/EngineMissing.svelte";
  import { about } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { TABS, insights, type Period, type Tab } from "../lib/insights.svelte";
  import type { Side, Source, TimeClass } from "../lib/ipc";

  onMount(() => insights.start());

  const f = $derived(insights.filters);
  const data = $derived(insights.data);
  const report = $derived(data?.report ?? null);
  const options = $derived(data?.options ?? null);
  const rest = $derived(report ? report.games - report.analyzed : 0);

  /** From the half-moves left and the measured time per half-move of a first analysis. */
  const estimate = $derived(data?.ms_per_ply ? about((data.rest_plies * data.ms_per_ply) / 1000) : null);
  /** While the background analysis runs, the time left from its measured speed. */
  const running = $derived(analysis.status.state === "running" && !analysis.status.held && analysis.status.queued > 0);

  const periods: Period[] = ["3m", "12m", "all"];
  const sides: Side[] = ["white", "black"];

  function onTabKey(e: KeyboardEvent) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const i = TABS.indexOf(insights.tab);
    const next = TABS[(i + (e.key === "ArrowRight" ? 1 : TABS.length - 1)) % TABS.length];
    insights.setTab(next);
    document.getElementById(`ins-tab-${next}`)?.focus();
  }
</script>

<section class="ins" aria-label={m.insights.title}>
  <div class="ins-wrap">
    <header class="ins-head">
      <h1>{m.insights.title}</h1>
      {#if options}
        <div class="ins-filters" role="group" aria-label={m.insights.filtersLabel}>
          {#if options.sources.length > 1}
            <div class="seg sm" role="group" aria-label={m.insights.platform}>
              <button aria-pressed={f.source === "all"} onclick={() => insights.setFilters((x) => (x.source = "all"))}>{m.insights.allPlatforms}</button>
              {#each options.sources as s (s)}
                <button aria-pressed={f.source === s} onclick={() => insights.setFilters((x) => (x.source = s as Source))}>{m.games.sources[s]}</button>
              {/each}
            </div>
          {/if}
          {#if options.time_classes.length > 1}
            <div class="seg sm" role="group" aria-label={m.insights.timeControl}>
              <button aria-pressed={f.time === "all"} onclick={() => insights.setFilters((x) => (x.time = "all"))}>{m.insights.allTimes}</button>
              {#each options.time_classes as c (c)}
                <button aria-pressed={f.time === c} onclick={() => insights.setFilters((x) => (x.time = c as TimeClass))}>{m.games.timeClasses[c]}</button>
              {/each}
            </div>
          {/if}
          <div class="seg sm" role="group" aria-label={m.insights.color}>
            <button aria-pressed={f.color === "both"} onclick={() => insights.setFilters((x) => (x.color = "both"))}>{m.insights.bothColors}</button>
            {#each sides as s (s)}
              <button aria-pressed={f.color === s} onclick={() => insights.setFilters((x) => (x.color = s))}>{m.games.sides[s]}</button>
            {/each}
          </div>
          <div class="seg sm" role="group" aria-label={m.insights.period}>
            {#each periods as p (p)}
              <button aria-pressed={f.period === p} onclick={() => insights.setFilters((x) => (x.period = p))}>{m.insights.periods[p]}</button>
            {/each}
          </div>
          {#if options.computers}
            <label class="ins-check" title={m.insights.computersTitle}>
              <input type="checkbox" checked={f.computers} onchange={(e) => insights.setFilters((x) => (x.computers = e.currentTarget.checked))} />
              {m.insights.computers}
            </label>
          {/if}
        </div>
      {/if}
      {#if report && report.games > 0}
        <p class="ins-coverage">
          <span><b class="num">{report.games.toLocaleString("en-GB")}</b> {fmt(m.insights.games, { n: report.games })}</span>
          <span><b class="num">{report.analyzed.toLocaleString("en-GB")}</b> {m.insights.analyzed}</span>
          {#if rest > 0 && running}
            <span class="ins-running">
              {m.insights.analyzingNoTime}{#if analysis.status.remaining_s !== null}<span class="dim">{fmt(m.time.left, { time: about(analysis.status.remaining_s) })}</span>{/if}
            </span>
            <span class="note">{m.insights.restNote}</span>
          {:else if rest > 0 && engine.missing}
            <span class="note">{m.insights.restNote}</span>
          {:else if rest > 0}
            <button class="link-btn" title={m.insights.analyzeTitle} onclick={() => insights.analyzeRest()}>
              {fmt(rest === 1 ? m.insights.analyzeRestOne : m.insights.analyzeRest, { n: rest.toLocaleString("en-GB") })}{#if estimate}, {estimate}{/if}
            </button>
            <span class="note">{m.insights.restNote}</span>
          {:else}
            <span class="note">{m.insights.allNote}</span>
          {/if}
        </p>
        {#if rest > 0 && engine.missing}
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
      <div class="empty">
        <h2>{m.insights.emptyTitle}</h2>
        <p>{m.insights.emptyBody}</p>
        <div class="empty-actions"><button class="btn md" onclick={() => app.go("review")}>{m.nav.review}</button></div>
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
          <Overview {report} />
        {:else if insights.tab === "accuracy"}
          <Accuracy {report} />
        {:else if insights.tab === "results"}
          <Results {report} />
        {:else if insights.tab === "openings"}
          <Openings {report} />
        {:else if insights.tab === "time"}
          <Time {report} />
        {:else}
          <Motifs {report} />
        {/if}
      </div>
    {/if}
  </div>
</section>
