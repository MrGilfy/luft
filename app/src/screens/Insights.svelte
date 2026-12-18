<script lang="ts">
  // Insights: one report over the user's finished games. The filters (choice rows, one below the
  // other, the period last) scope the whole page; the coverage line says how many games are analyzed and offers to analyze the rest;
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
  const rest = $derived(report ? report.games - report.analyzed : 0);

  /** From the half-moves left and the measured time per half-move of a first analysis. */
  const estimate = $derived(data?.ms_per_ply ? about((data.rest_plies * data.ms_per_ply) / 1000) : null);
  /** While the background analysis runs, the time left from its measured speed. */
  const running = $derived(analysis.status.state === "running" && !analysis.status.held && analysis.status.queued > 0);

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
        <div class="crows ins-filters" role="group" aria-label={m.insights.filtersLabel}>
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
          <div class="crow">
            <span class="lab">{m.choice.period}</span>
            <div class="ctl"><Choice label={m.choice.period} options={periodOptions} value={f.period} onchange={(v) => insights.setFilters((x) => (x.period = v))} /></div>
          </div>
          {#if f.period === "custom"}
            <div class="crow">
              <span class="lab"></span>
              <div class="ctl dates">
                <input class="field" type="date" aria-label={m.choice.from} value={f.from} onchange={(e) => insights.setFilters((x) => (x.from = e.currentTarget.value))} />
                <span>{m.choice.dateTo}</span>
                <input class="field" type="date" aria-label={m.choice.to} value={f.to} onchange={(e) => insights.setFilters((x) => (x.to = e.currentTarget.value))} />
              </div>
            </div>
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
