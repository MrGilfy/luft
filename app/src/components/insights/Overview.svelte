<script lang="ts">
  // Overview tab: three big numbers (accuracy, score, rating), the last games as colored
  // squares (runs of the same result drawn as one block so streaks stand out), the three
  // biggest issues (only where the numbers are clearly apart) and the latest mistakes as boards.
  import { app } from "../../lib/app.svelte";
  import { shortDate, signed } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import { insights, sample } from "../../lib/insights.svelte";
  import type { InsightsReport, LastGame, RatingPool } from "../../lib/ipc";
  import PoolSwitch from "../PoolSwitch.svelte";
  import { puzzles } from "../../lib/puzzles.svelte";
  import MiniBoard from "./MiniBoard.svelte";
  import Spark from "./Spark.svelte";
  import Wdl from "./Wdl.svelte";
  import { issueCard, type IssueCard } from "./findings";
  import { acc1, around, gamesCount, motifName, pct, poolName } from "./names";

  let { report, outdated }: { report: InsightsReport; outdated: number } = $props();
  const o = $derived(report.overview);
  const t = $derived(o.score.tally);
  const n = $derived(t.won + t.drawn + t.lost);
  /** The games of each result (the endings group them all). */
  const ids = $derived({
    win: report.results.won_by.flatMap((g) => g.ids),
    draw: report.results.drawn_by.flatMap((g) => g.ids),
    loss: report.results.lost_by.flatMap((g) => g.ids),
  });

  const trend = $derived.by(() => {
    const a = o.accuracy;
    if (!a?.recent || !a.before) return null;
    const apart = a.recent.high < a.before.low || a.before.high < a.recent.low;
    if (!apart) return { text: m.insights.noChange, clear: false };
    const up = a.recent.mean > a.before.mean;
    return { text: fmt(up ? m.insights.trendUp : m.insights.trendDown, { now: acc1(a.recent.mean), before: acc1(a.before.mean) }), clear: true };
  });

  // The rating of one pool (platform and time control, never mixed), a switch between the pools
  // the filters leave; preset to the pool played most of the last 60 rated games.
  const poolKey = (p: RatingPool) => `${p.source}|${p.time_class ?? ""}`;
  const lately = $derived.by(() => {
    const recent = o.pools.flatMap((p) => p.points.map((pt) => [pt[0], poolKey(p)] as const)).sort((a, b) => b[0] - a[0]).slice(0, 60);
    const counts = new Map<string, number>();
    for (const [, k] of recent) counts.set(k, (counts.get(k) ?? 0) + 1);
    return [...o.pools].sort((a, b) => (counts.get(poolKey(b)) ?? 0) - (counts.get(poolKey(a)) ?? 0) || b.ids.length - a.ids.length);
  });
  const pool = $derived(lately.find((p) => poolKey(p) === insights.ratingPool) ?? lately[0] ?? null);
  const poolChoices = $derived(lately.map((p) => ({ key: poolKey(p), name: poolName(p, " "), rating: p.points[p.points.length - 1][1], games: p.ids.length })));

  /** The last games in runs of the same result. */
  const runs = $derived.by(() => {
    const out: LastGame[][] = [];
    for (const g of o.last) {
      const run = out[out.length - 1];
      if (run && run[0].outcome === g.outcome) run.push(g);
      else out.push([g]);
    }
    return out;
  });
  const lastTally = $derived({
    won: o.last.filter((g) => g.outcome === "win").length,
    drawn: o.last.filter((g) => g.outcome === "draw").length,
    lost: o.last.filter((g) => g.outcome === "loss").length,
  });
  const streak = $derived.by(() => {
    const run = runs[runs.length - 1];
    return run && run.length >= 3 ? fmt(m.insights.streak, { n: run.length, what: m.insights.streakWhat[run[0].outcome] }) : null;
  });
  const cards = $derived(o.issues.map(issueCard));
  const fewer = $derived(
    cards.length === 0 ? m.insights.issuesNone : cards.length === 1 ? m.insights.issuesOne : cards.length === 2 ? m.insights.issuesTwo : null,
  );
  function evidence(c: IssueCard) {
    if (c.moves) insights.showMoves(c.title, c.moves);
    else if (c.ids) insights.show(c.title, c.ids);
  }
  function train(theme: string) {
    puzzles.train(theme);
    app.go("puzzles");
  }

  const letter = (g: LastGame) => (g.outcome === "draw" ? "½" : m.games.outcomeLetter[g.outcome]);
  const title = (g: LastGame) =>
    [shortDate(g.played_at), g.opponent, m.games.sides[g.color], g.opening, g.accuracy !== null ? fmt(m.insights.accuracyOf, { n: acc1(g.accuracy) }) : null]
      .filter(Boolean)
      .join(", ");
</script>

<div class="ins-stats">
  <div class="ins-stat">
    <button class="ins-stat-label" onclick={() => insights.show(m.insights.sel.analyzed, o.accuracy?.ids ?? [])}>{m.insights.accuracy}</button>
    {#if o.accuracy && sample(o.accuracy.mean.n) !== "counts"}
      <div class="big-row"><div class="big num">{acc1(o.accuracy.mean.mean)}</div><Spark values={o.accuracy.running} /></div>
      <!-- Structure instead of separators: the count, then the trend on a line of its own. -->
      <div class="kvs sub">
        <button class="ins-num count" onclick={() => insights.show(m.insights.sel.analyzed, o.accuracy?.ids ?? [])}
          ><b>{o.accuracy.mean.n.toLocaleString("en-GB")}</b>{o.accuracy.mean.n === 1 ? m.insights.analyzedWordOne : m.insights.analyzedWord}</button
        >
      </div>
      {#if trend}<div class="sub faint"><span class:trend={trend.clear}>{trend.text}</span></div>{/if}
    {:else}
      <div class="big faint">—</div>
      <div class="sub">{#if !o.accuracy && outdated > 0}{m.insights.update.tile}{:else}{o.accuracy?.mean.n === 1 ? m.insights.analyzedGame : fmt(m.insights.analyzedGames, { n: o.accuracy?.mean.n ?? 0 })}, {m.insights.tooFew}{/if}</div>
    {/if}
  </div>

  <div class="ins-stat">
    <span class="ins-stat-label">{m.insights.score}</span>
    {#if sample(n) !== "counts"}
      <div class="big-row"><div class="big num">{pct(t.score)}</div><Wdl tally={t} /></div>
    {:else}
      <div class="big faint">—</div>
    {/if}
    <!-- The number bold, the word muted, space between the three. -->
    <div class="kvs sub">
      <button class="ins-num count" onclick={() => insights.show(m.games.outcomes.win, ids.win)}><b>{t.won.toLocaleString("en-GB")}</b>{m.insights.countWords.won}</button>
      <button class="ins-num count" onclick={() => insights.show(m.games.outcomes.draw, ids.draw)}><b>{t.drawn.toLocaleString("en-GB")}</b>{m.insights.countWords.drawn}</button>
      <button class="ins-num count" onclick={() => insights.show(m.games.outcomes.loss, ids.loss)}><b>{t.lost.toLocaleString("en-GB")}</b>{m.insights.countWords.lost}</button>
    </div>
  </div>

  <div class="ins-stat">
    <span class="ins-stat-label">{m.insights.rating}</span>
    {#if pool}
      {@const last = pool.points[pool.points.length - 1][1]}
      {@const settled = pool.provisional > 0 && pool.points.length - pool.provisional >= 5 ? pool.points.slice(pool.provisional) : pool.points}
      <div class="big-row"><div class="big num">{last}</div>{#if pool.ids.length >= 10}<Spark values={settled.map((p) => p[1])} />{/if}</div>
      <!-- The rating pool as a switch, its trend beside it. -->
      <div class="ins-pool sub">
        <PoolSwitch pools={poolChoices} value={poolKey(pool)} onchange={(k) => insights.setRatingPool(k)} />
        {#if pool.ids.length >= 10}
          {@const [before, after] = around(m.insights.since, "change", { date: shortDate(settled[0][0]) })}
          <span>{before}<span class="trend num">{signed(last - settled[0][1])}</span>{after}</span>
        {:else}
          <span>{gamesCount(pool.ids.length)}</span>
        {/if}
      </div>
    {:else}
      <div class="big faint">—</div>
      <div class="sub">{m.insights.noRated}</div>
    {/if}
  </div>
</div>

<div class="ins-sub-head">
  <span class="label">{m.insights.issuesTitle}</span>
  <span class="aside">{m.insights.issuesAside}</span>
</div>
{#if cards.length}
  <div class="ins-issues">
    {#each cards as c, i (c.title)}
      <article class="ins-issue">
        <span class="ins-issue-n">{i + 1}</span>
        <h3>{c.title}</h3>
        <p>{c.text}</p>
        <button class="ins-num evidence" onclick={() => evidence(c)}>{c.evidence}</button>
        <div class="ins-issue-foot">
          {#if c.train}<button class="btn sm" onclick={() => train(c.train!)}>{fmt(m.insights.issue.train, { theme: motifName(c.train) })}</button>{/if}
          <button class="link-btn" onclick={() => insights.setTab(c.tab)}>{m.insights.issue.see[c.tab]} →</button>
        </div>
      </article>
    {/each}
  </div>
{/if}
{#if fewer}
  <p class="ins-finding quiet">{fewer} {outdated > 0 ? m.insights.update.narrow : report.analyzed < report.games ? m.insights.narrowRest : m.insights.narrowMore}</p>
{/if}

{#if o.latest.length}
  <div class="ins-sub-head">
    <span class="label">{m.insights.latestTitle}</span>
    <span class="aside">
      <span>{m.insights.latestAside}</span>
      <button class="ins-num" onclick={() => insights.showMoves(m.insights.sel.mistakes, o.mistakes)}>{fmt(m.insights.latestAll, { n: o.mistakes.length })}</button>
    </span>
  </div>
  <div class="ins-mboards">
    {#each o.latest as b (`${b.game}:${b.ply}`)}
      <MiniBoard board={b} />
    {/each}
  </div>
{/if}

{#if o.last.length}
  <div class="ins-sub-head">
    <span class="label">{fmt(m.insights.lastGames, { n: o.last.length })}</span>
    <!-- Counts as number and word, the streak and the reading hint set apart by space. -->
    <span class="aside kvs">
      {#each ["won", "drawn", "lost"] as const as key (key)}<span class="count"><b>{lastTally[key]}</b>{m.insights.countWords[key]}</span>{/each}
      {#if streak}<span>{streak}</span>{/if}
      <span>{m.insights.newestRight}</span>
    </span>
  </div>
  <div class="ins-last">
    {#each runs as run, i (i)}
      <span class="run">
        {#each run as g (g.id)}
          <button
            class="res-sq {g.outcome}"
            title={title(g)}
            aria-label={fmt(m.insights.squareLabel, { outcome: m.games.outcomes[g.outcome], opponent: g.opponent, date: shortDate(g.played_at) })}
            onclick={() => app.openReview(g.id)}><span>{letter(g)}</span></button>
        {/each}
      </span>
    {/each}
  </div>
{/if}
