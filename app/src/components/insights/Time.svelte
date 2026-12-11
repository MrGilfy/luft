<script lang="ts">
  // Time tab: thinking time per move by phase (one time control at a time), time trouble as
  // three facts, and the share of mistakes by clock left and by thinking time, counted only
  // while the game was still open. Every number opens its games, a column its moves.
  import { fmt, m } from "../../lib/i18n";
  import { insights, sample } from "../../lib/insights.svelte";
  import type { Bucket, InsightsReport } from "../../lib/ipc";
  import Columns from "./Columns.svelte";
  import { timeSentence } from "./findings";
  import { around, clockText, controlName, pct, secs } from "./names";

  let { report }: { report: InsightsReport } = $props();
  const t = $derived(report.time);

  const key = (c: { base_s: number; increment_s: number }) => `${c.base_s}+${c.increment_s}`;
  const withPhases = $derived(t.controls.filter((c) => c.phases.length > 0));
  const control = $derived(withPhases.find((c) => key(c) === insights.control) ?? withPhases[0] ?? null);
  /** The time trouble line of the most played time control. */
  const main = $derived(t.controls[0] ?? null);

  const axis = $derived.by(() => {
    if (!control) return null;
    const max = Math.max(20_000, Math.ceil(Math.max(...control.phases.map((p) => p.q3_ms)) / 10_000) * 10_000);
    const x = (v: number) => Math.min(100, (v / max) * 100);
    return { max, x };
  });

  const n = (g: { tally: { won: number; drawn: number; lost: number } }) => g.tally.won + g.tally.drawn + g.tally.lost;
  const compare = $derived.by(() => {
    if (n(t.trouble) < 10 || n(t.calm) < 10) return m.insights.tooFewCompare;
    if (t.trouble.tally.high < t.calm.tally.low) return m.insights.clearlyLower;
    if (t.trouble.tally.low > t.calm.tally.high) return m.insights.clearlyHigher;
    return m.insights.withinRange;
  });
  const better = $derived(
    t.lost_on_time_analyzed < t.lost_on_time.length
      ? around(m.insights.fromBetterOf, "n", { m: t.lost_on_time_analyzed })
      : around(m.insights.fromBetter, "n"),
  );

  function openClock(b: Bucket, name: string) {
    insights.showMoves(fmt(m.insights.sel.clockMoves, { bucket: name }), b.bad);
  }
  function openTime(b: Bucket, name: string) {
    insights.showMoves(fmt(m.insights.sel.timeMoves, { bucket: name }), b.bad);
  }
</script>

{#if t.timed === 0}
  <p class="ins-also">{m.insights.noTimed}</p>
{:else}
  <p class="ins-finding" class:quiet={!report.findings.time}>{timeSentence(report)}</p>
  <div class="ins-sub-head">
    <span class="label">{m.insights.perMove}</span>
    {#if control}<span class="aside">{fmt(m.insights.perMoveAside, { control: controlName(control.base_s, control.increment_s) })}</span>{/if}
  </div>
  {#if withPhases.length > 1}
    <div class="ins-chart-head">
      <div class="seg sm" role="group" aria-label={m.insights.controlLabel}>
        {#each withPhases as c (key(c))}
          <button aria-pressed={control === c} onclick={() => (insights.control = key(c))}>{controlName(c.base_s, c.increment_s)}</button>
        {/each}
      </div>
    </div>
  {/if}
  {#if control && axis}
    <div class="ins-tpm">
      {#each control.phases as p (p.phase)}
        <span class="ph">{m.insights.phaseNames[p.phase]}</span>
        <span class="big num">{secs(p.median_ms)}</span>
        <svg width="100%" height="22" aria-hidden="true">
          <line class="base" x1="0" x2="100%" y1="11" y2="11" />
          <rect class="iqr" x="{axis.x(p.q1_ms)}%" y="7" width="{Math.max(0.5, axis.x(p.q3_ms) - axis.x(p.q1_ms))}%" height="8" rx="4" />
          <line class="med" x1="{axis.x(p.median_ms)}%" x2="{axis.x(p.median_ms)}%" y1="3" y2="19" />
        </svg>
        <span class="at-start num">{fmt(m.insights.leftAtStart, { clock: clockText(p.left_at_start_ms) })}</span>
      {/each}
      <span></span><span></span>
      <div class="ins-axis" aria-hidden="true"><span>0 s</span><span>{axis.max / 2000} s</span><span>{axis.max / 1000} s</span></div>
      <span></span>
    </div>
  {:else}
    <p class="ins-also">{m.insights.noPhases}</p>
  {/if}

  <div class="ins-sub-head">
    <span class="label">{m.insights.timeTrouble}</span>
    {#if main}
      <span class="aside">{fmt(m.insights.troubleAside, {
        clock: clockText((main.base_s + 40 * main.increment_s) * 100),
        control: controlName(main.base_s, main.increment_s),
      })}</span>
    {/if}
  </div>
  <div class="ins-facts">
    <div class="ins-fact">
      <span class="label">{m.insights.troubleGames}</span>
      <div class="v num">
        <button class="ins-num" onclick={() => insights.show(m.insights.sel.trouble, t.trouble.ids)}>{t.trouble.ids.length}</button>
        <span class="faint">{fmt(m.insights.ofTimed, { n: t.timed })}</span>
      </div>
      <div class="s">{fmt(m.insights.troubleShare, { pct: pct(t.trouble.ids.length / t.timed) })}</div>
    </div>
    <div class="ins-fact">
      <span class="label">{m.insights.scoreIn}</span>
      {#if sample(n(t.trouble)) === "counts"}
        <div class="v num faint">—</div>
      {:else}
        <div class="v num" class:few={sample(n(t.trouble)) === "few"}>
          {pct(t.trouble.tally.score)}
          <span class="faint">{fmt(m.insights.scoreVs, { pct: pct(t.calm.tally.score) })}</span>
        </div>
      {/if}
      <div class="s">{compare}</div>
    </div>
    <div class="ins-fact">
      <span class="label">{m.insights.lostOnTime}</span>
      <div class="v num"><button class="ins-num" onclick={() => insights.show(m.insights.sel.lostOnTime, t.lost_on_time)}>{t.lost_on_time.length}</button></div>
      {#if t.lost_on_time_analyzed > 0}
        <div class="s">{better[0]}<button class="ins-num" onclick={() => insights.show(m.insights.sel.lostBetter, t.lost_on_time_better)}>{t.lost_on_time_better.length}</button>{better[1]}</div>
      {/if}
    </div>
  </div>

  {#if t.analyzed_moves > 0}
    <div class="ins-two">
      <Columns title={m.insights.byClock} axis={m.insights.clockAxis} buckets={t.by_clock} names={m.insights.clockKeys} open={openClock} />
      <Columns title={m.insights.byMoveTime} axis={m.insights.timeAxis} buckets={t.by_move_time} names={m.insights.timeKeys} open={openTime} />
    </div>
    <p class="ins-note">{fmt(m.insights.bucketsNote, { n: t.analyzed_moves.toLocaleString("en-GB") })}</p>
    {#if t.decided_moves > 0}<p class="ins-note">{fmt(m.insights.decidedNote, { n: t.decided_moves.toLocaleString("en-GB") })}</p>{/if}
  {:else}
    <p class="ins-also">{m.insights.noMistakeData}</p>
  {/if}
{/if}
