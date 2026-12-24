<script lang="ts">
  // Review area, game list: one calm column of two-line rows,
  // search visible, the filters (period first) behind "Filters" as choice rows, what they keep
  // as a sentence beside the button. A click opens the review.
  // Also: sync status, PGN import (file dialog, Ctrl+O, drag and drop onto this screen only).
  import { onMount, tick } from "svelte";
  import FileUp from "@lucide/svelte/icons/file-up";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Search from "@lucide/svelte/icons/search";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import GameMarks from "../components/GameMarks.svelte";
  import ImportDialogs from "../components/ImportDialogs.svelte";
  import RatingSpark from "../components/RatingSpark.svelte";
  import SidePawn from "../components/SidePawn.svelte";
  import StatusBar from "../components/StatusBar.svelte";
  import { app } from "../lib/app.svelte";
  import { dayGroup, other, player, ratingChange, signed, timeControl, timeOfDay } from "../lib/format";
  import Choice, { type Option } from "../components/Choice.svelte";
  import { activeCount, filterSentence, games, isFiltered, timeGroupsOf, type Mode, type TimeGroup } from "../lib/games.svelte";
  import { PERIODS } from "../lib/period";
  import { fmt, m } from "../lib/i18n";
  import { inApp, ipc, type GameRow, type Outcome, type Side, type Source } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  type Key = "sources" | "times" | "outcomes" | "colors" | "modes";
  /** The filter rows; sources and time controls offer only what there are games for, and a row
   *  with a single choice is left out (as in Insights). */
  const rows = $derived.by((): { label: string; key: Key; options: Option<string>[] }[] => {
    const o = games.options;
    const sources = (o?.sources ?? (["lichess", "chesscom", "pgn"] as Source[])).map((s) => ({ value: s, label: m.games.sources[s] }));
    const times = (o ? timeGroupsOf(o.time_classes) : (["bullet", "blitz", "rapid", "classical", "daily"] as TimeGroup[])).map((t) => ({ value: t, label: m.games.timeClasses[t] }));
    return [
      { label: m.games.source, key: "sources" as const, options: sources },
      { label: m.games.time, key: "times" as const, options: times },
      { label: m.games.result, key: "outcomes" as const, options: (["win", "draw", "loss"] as Outcome[]).map((x) => ({ value: x, label: m.games.outcomes[x] })) },
      { label: m.games.color, key: "colors" as const, options: (["white", "black"] as Side[]).map((x) => ({ value: x, label: m.games.sides[x] })) },
      { label: m.games.mode, key: "modes" as const, options: (["rated", "casual"] as Mode[]).map((x) => ({ value: x, label: m.games.modes[x] })) },
    ].filter((r) => r.options.length > 1);
  });
  const periodOptions = PERIODS.map((p) => ({ value: p, label: m.choice.periods[p] }));

  const f = $derived(games.filters);
  const count = $derived(activeCount(f));
  const linked = $derived(Object.values(settings.value.accounts).some(Boolean));
  const summary = $derived(games.summary);
  let showDetails = $state(false);
  // Design checks in a plain browser: `&filters` opens the popover.
  let popover = $state(!inApp && import.meta.env.DEV && typeof location !== "undefined" && new URLSearchParams(location.search).has("filters"));
  let searchInput = $state<HTMLInputElement>();
  let filterButton = $state<HTMLButtonElement>();
  let pop = $state<HTMLDivElement>();
  let popLeft = $state(0);
  let popMax = $state(600);

  /** The popover under its button, but always inside the window: it moves left as far as it
   *  must and scrolls inside when the window is low (Done stays in view). */
  function placePopover() {
    if (!pop || !filterButton) return;
    const bar = pop.offsetParent as HTMLElement | null;
    const room = (bar?.clientWidth ?? window.innerWidth) - pop.offsetWidth - 16;
    popLeft = Math.max(0, Math.min(filterButton.offsetLeft, room));
    popMax = Math.max(160, window.innerHeight - pop.getBoundingClientRect().top - 16);
  }
  $effect(() => {
    if (!popover || !pop) return;
    placePopover();
    window.addEventListener("resize", placePopover);
    return () => window.removeEventListener("resize", placePopover);
  });
  let feedWrap = $state<HTMLDivElement>();
  let query = $state(games.filters.query);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  /** Games grouped by day (or by month or year for incomplete PGN dates). */
  const days = $derived.by(() => {
    const out: { key: string; label: string; rows: GameRow[] }[] = [];
    for (const row of games.rows) {
      const g = dayGroup(row.played_at, row.date_precision);
      if (out.length === 0 || out[out.length - 1].key !== g.key) out.push({ key: g.key, label: g.label, rows: [] });
      out[out.length - 1].rows.push(row);
    }
    return out;
  });

  function onSearch() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => games.setFilters((x) => (x.query = query)), 200);
  }

  function resetFilters() {
    games.setFilters((x) => {
      x.sources = [];
      x.times = [];
      x.outcomes = [];
      x.colors = [];
      x.modes = [];
      x.period = "all";
    });
  }

  function backToInsights() {
    games.clearSelection();
    app.go("insights");
  }

  function resetAll() {
    query = "";
    games.resetFilters();
  }

  function onscroll() {
    if (feedWrap && feedWrap.scrollTop + feedWrap.clientHeight > feedWrap.scrollHeight - 600) void games.loadMore();
  }

  // Keep the keyboard selection in view.
  $effect(() => {
    const id = games.selectedId;
    void tick().then(() => feedWrap?.querySelector(`[data-id="${id}"]`)?.scrollIntoView({ block: "nearest" }));
  });

  const pct = (n: number) => (summary && summary.total ? Math.round((n / summary.total) * 100) : 0);

  onMount(() => {
    void games.start();
    const onKey = (e: KeyboardEvent) => {
      if (games.imports.step === "asking" || showDetails) return;
      const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
      if (e.key === "Escape" && popover) {
        popover = false;
        filterButton?.focus();
      } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void games.pickAndImport();
      } else if (e.key === "/" && !typing) {
        e.preventDefault();
        searchInput?.focus();
      } else if (e.key === "Escape" && e.target === searchInput) {
        searchInput?.blur();
      } else if (!typing && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
        e.preventDefault();
        games.move(e.key === "ArrowDown" ? 1 : -1);
      } else if (!typing && e.key === "Enter" && games.selectedId !== null && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault();
        app.openReview(games.selectedId, games.selection?.plies?.[games.selectedId] ?? null);
      }
    };
    window.addEventListener("keydown", onKey);
    const isPgn = (p: string) => p.toLowerCase().endsWith(".pgn");
    const unlistenDrop = ipc.onDragDrop((e) => {
      if (e.type === "enter") {
        const pgn = e.paths.filter(isPgn).length;
        games.dragging = { pgn, other: e.paths.length - pgn };
      } else if (e.type === "leave") {
        games.dragging = null;
      } else if (e.type === "drop") {
        games.dragging = null;
        const paths = e.paths.filter(isPgn);
        if (paths.length > 0) void games.beginImport(paths);
      }
    });
    return () => {
      window.removeEventListener("keydown", onKey);
      void unlistenDrop.then((u) => u());
      games.dragging = null;
    };
  });

  function opponent(row: GameRow) {
    return row.user_color ? player(row, other(row.user_color)) : null;
  }
</script>

<section class="list-screen list-col" aria-label={m.games.title}>
  <header class="games-head">
    <div>
      <h1>{m.games.title}</h1>
      <!-- Structure instead of separators: each count as number and word, its share muted beside it. -->
      <p class="summary kvs">
        {#if summary && summary.total > 0}
          <span class="count"><b class="num">{summary.total.toLocaleString("en-GB")}</b>{fmt(m.games.summaryWords.games, { n: summary.total })}</span>
          {#each [["won", summary.won], ["drawn", summary.drawn], ["lost", summary.lost]] as const as [key, n] (key)}
            <span class="count"><b class="num">{n.toLocaleString("en-GB")}</b>{m.games.summaryWords[key]} <span class="dim num">{fmt(m.games.share, { n: pct(n) })}</span></span>
          {/each}
        {:else if summary && (isFiltered(f) || games.selection || (games.total ?? 0) > 0)}
          {m.games.summaryNone}
        {/if}
      </p>
    </div>
    {#if games.total !== 0 || linked}<div class="head-actions">
      <button class="btn md ghost" title={m.sync.dropHint} onclick={() => games.pickAndImport()}>
        <FileUp size={20} strokeWidth={1.9} aria-hidden="true" />{m.games.importPgn} <span class="kbd">Ctrl O</span>
      </button>
      {#if linked}
        <button class="btn md" class:primary={games.total === 0} onclick={() => games.syncNow()} disabled={games.sync.running}>
          <RefreshCw size={20} strokeWidth={1.9} aria-hidden="true" />{m.games.syncNow}
        </button>
      {/if}
    </div>{/if}
  </header>

  {#if games.selection}
    {@const sel = games.selection}
    {@const gameText = sel.ids.length === 1 ? m.insights.gameCount : fmt(m.insights.gamesCount, { n: sel.ids.length })}
    {@const moveText = sel.moves ? (sel.moves === 1 ? m.insights.moveCount : fmt(m.insights.movesCount, { n: sel.moves })) : null}
    <div class="toolbar">
      <button class="btn md ghost" title={m.insights.clearSelection} onclick={backToInsights}>← {m.nav.insights}</button>
      <p class="sel-line">
        <b>{sel.label}</b>
        <span class="dim">{moveText ? fmt(m.insights.movesInGames, { moves: moveText, games: gameText }) : gameText}</span>
      </p>
    </div>
  {:else if games.total !== 0 || isFiltered(f)}
    <div class="toolbar" role="search" aria-label={m.games.filtersLabel}>
      <label class="search">
        <Search aria-hidden="true" />
        <input
          class="field"
          type="search"
          placeholder={m.games.search}
          aria-label={m.games.searchLabel}
          autocomplete="off"
          spellcheck="false"
          bind:this={searchInput}
          bind:value={query}
          oninput={onSearch}
        />
        <span class="kbd">/</span>
      </label>
      <button class="btn md filter-btn" aria-expanded={popover} aria-haspopup="dialog" bind:this={filterButton} onclick={() => (popover = !popover)}>
        <SlidersHorizontal size={18} strokeWidth={1.9} aria-hidden="true" />{m.games.filters}
        {#if count > 0}<span class="badge-count" aria-label={fmt(m.games.filtersActive, { n: count })}>{count}</span>{/if}
      </button>
      {#if count > 0}<span class="say filter-say">{filterSentence(f)} <button class="link-btn" onclick={resetFilters}>{m.games.reset}</button></span>{/if}
      <RatingSpark />
      {#if popover}
        <div class="popover" role="dialog" aria-label={m.games.filters} bind:this={pop} style:left="{popLeft}px" style:--pop-max="{popMax}px">
          <div class="crows">
            <div class="crow">
              <span class="lab" id="gf-period">{m.choice.period}</span>
              <div class="ctl"><Choice label={m.choice.period} options={periodOptions} value={f.period} onchange={(v) => games.setFilters((x) => (x.period = v))} /></div>
            </div>
            {#if f.period === "custom"}
              <div class="crow">
                <span class="lab"></span>
                <div class="ctl dates">
                  <input class="field" type="date" aria-label={m.choice.from} value={f.from} onchange={(e) => games.setFilters((x) => (x.from = e.currentTarget.value))} />
                  <span>{m.choice.dateTo}</span>
                  <input class="field" type="date" aria-label={m.choice.to} value={f.to} onchange={(e) => games.setFilters((x) => (x.to = e.currentTarget.value))} />
                </div>
              </div>
            {/if}
            {#each rows as row (row.key)}
              <div class="crow">
                <span class="lab">{row.label}</span>
                <div class="ctl"><Choice multi label={row.label} options={row.options} values={f[row.key] as string[]} onchangeall={(v) => games.setFilters((x) => ((x[row.key] as string[]) = v))} /></div>
              </div>
            {/each}
          </div>
          <div class="pop-foot">
            <button class="link-btn" onclick={resetFilters}>{m.games.reset}</button>
            <button class="btn sm" onclick={() => (popover = false)}>{m.games.done}</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  {#if games.error}
    <div class="no-match" role="alert"><p>{fmt(m.games.loadError, { error: games.error })}</p></div>
  {:else if games.total === 0 && !isFiltered(f) && !games.selection}
    <div class="empty">
      <h2>{games.sync.running ? m.games.emptySyncing : m.games.emptyTitle}</h2>
      {#if !games.sync.running}
        <p>{linked ? m.games.emptySync : m.games.emptyLink}</p>
        <div class="empty-actions">
          {#if !linked}<button class="btn md primary" onclick={() => app.showSettings("accounts")}>{m.games.linkAccount}</button>{/if}
          <button class="btn md" onclick={() => games.pickAndImport()}>{m.games.importPgn}</button>
        </div>
      {/if}
    </div>
  {:else if games.rows.length === 0 && summary}
    <div class="no-match">
      {#if query.trim() && count === 0}
        <h2>{fmt(m.games.noMatchSearch, { q: query.trim() })}</h2>
        <p><button class="btn md" onclick={resetAll}>{m.games.clearSearch}</button></p>
      {:else}
        <h2>{m.games.noMatchTitle}</h2>
        <p><button class="btn md" onclick={resetAll}>{m.games.reset}</button></p>
      {/if}
    </div>
  {:else}
    <div class="feed-wrap" bind:this={feedWrap} {onscroll} use:scrollEdge>
      <div class="feed" role="listbox" aria-label={m.games.title}>
        {#each days as day (day.key)}
          <div role="group" aria-labelledby="day-{day.key}">
            <!-- The day is read out for its group; on the screen every row has its date. -->
            <div class="visually-hidden" id="day-{day.key}">{day.label}, {day.rows.length === 1 ? m.games.dayCountOne : fmt(m.games.dayCount, { n: day.rows.length })}</div>
            {#each day.rows as row (row.id)}
              {@const opp = opponent(row)}
              {@const me = row.user_color ? player(row, row.user_color) : null}
              {@const change = me ? ratingChange(me) : null}
              <div
                class="feed-row"
                role="option"
                data-id={row.id}
                aria-selected={row.id === games.selectedId}
                onclick={() => app.openReview(row.id, games.selection?.plies?.[row.id] ?? null)}
                onkeydown={(e) => e.key === "Enter" && app.openReview(row.id, games.selection?.plies?.[row.id] ?? null)}
                tabindex="-1"
              >
                <GameMarks kind="result" {row} />
                <div style="min-width: 0">
                  <div class="l1">
                    {#if opp}
                      <span class="opp" title={opp.name}>{opp.name}</span>{#if opp.rating_before ?? opp.rating_after}<span class="rt num">{opp.rating_before ?? opp.rating_after}</span>{/if}
                      {#if row.vs_computer}<span class="tag-quiet">{m.games.vsComputer}</span>{/if}
                    {:else}
                      <span class="opp" title={fmt(m.games.vs, { white: row.white.name, black: row.black.name })}>{fmt(m.games.vs, { white: row.white.name, black: row.black.name })}</span>
                    {/if}
                  </div>
                  <div class="l2">
                    <span class="op-name">{#if row.user_color}<SidePawn side={row.user_color} />{/if}{row.opening_name ?? (row.variant === "chess960" ? m.game.chess960 : row.variant === "from-position" ? m.game.fromPosition : "")}</span>
                  </div>
                </div>
                <!-- Structure instead of separators: the time class over the time control, then where and when. -->
                <span class="kv end tc">
                  {#if row.time_class}<span class="k">{m.games.timeClasses[row.time_class]}</span>{/if}
                  {#if timeControl(row)}<span class="v num">{timeControl(row)}</span>{/if}
                </span>
                <span class="when" title={row.date_precision === "time" ? timeOfDay(row.played_at) : undefined}>
                  <GameMarks kind="source" {row} />
                  <span class="date">{day.label}</span>
                </span>
                {#if row.rated === false}
                  <span class="change casual" title={m.games.casualTitle}>{m.games.casual}</span>
                {:else if change !== null}
                  <span class="change {change > 0 ? 'up' : change < 0 ? 'down' : 'zero'}">{signed(change)}</span>
                {:else}
                  <span></span>
                {/if}
                <GameMarks kind="analysis" {row} />
                <span class="go" aria-hidden="true">›</span>
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <StatusBar ondetails={() => (showDetails = true)} />

  {#if games.dragging}
    <div class="dropzone">
      <FileUp aria-hidden="true" />
      <strong>{m.pgn.dropTitle}</strong>
      <p>{games.dragging.pgn === 0 ? m.pgn.dropNone : games.dragging.pgn === 1 ? m.pgn.dropFile : fmt(m.pgn.dropFiles, { n: games.dragging.pgn })}</p>
      {#if games.dragging.pgn > 0}<p class="dim">{m.pgn.dropSkip}</p>{/if}
    </div>
  {/if}
</section>

<ImportDialogs bind:showDetails />

<style>
  .empty {
    flex: 1;
    display: grid;
    place-content: center;
    text-align: center;
    gap: var(--space-3);
    padding: var(--space-8);
  }
  .empty h2 {
    font: var(--weight-semibold) var(--text-xl) / var(--leading-snug) var(--font-ui);
  }
  .empty p {
    color: var(--muted);
    max-width: 42ch;
  }
  .empty-actions {
    display: flex;
    gap: var(--space-2);
    justify-content: center;
    margin-top: var(--space-2);
  }
  .no-match {
    flex: 1;
  }
  .btn:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
