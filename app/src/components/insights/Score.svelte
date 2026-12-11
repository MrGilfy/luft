<script lang="ts">
  // A score with its 95 % range, by the sample-size rules: under 5 games only the counts,
  // 5 to 9 faded and marked "few games", from 10 normal.
  import { fmt, m } from "../../lib/i18n";
  import { sample } from "../../lib/insights.svelte";
  import type { Tally } from "../../lib/ipc";

  let { tally }: { tally: Tally } = $props();
  const W = 84;
  const n = $derived(tally.won + tally.drawn + tally.lost);
  const kind = $derived(sample(n));
  const pct = (x: number) => `${Math.round(x * 100)}%`;
</script>

{#if kind === "counts"}
  <!-- Under 5 games only the counts: the number bold, its letter muted, space between. -->
  <span class="ins-counts num kvs">
    {#each ["won", "drawn", "lost"] as const as key (key)}<span class="count"><b>{tally[key]}</b>{m.insights.countLetters[key]}</span>{/each}
  </span>
{:else}
  <span class="ins-score" class:few={kind === "few"} title={fmt(m.insights.scoreTitle, { score: pct(tally.score), low: pct(tally.low), high: pct(tally.high) })}>
    <span class="val num">{pct(tally.score)}</span>
    <svg width={W} height="14" viewBox="0 0 {W} 14" aria-hidden="true">
      <line class="track" x1="0" x2={W} y1="7" y2="7" />
      <line class="mid" x1={W / 2} x2={W / 2} y1="2" y2="12" />
      <rect class="range" x={tally.low * W} y="5" width={Math.max(2, (tally.high - tally.low) * W)} height="4" rx="2" />
      <circle class="dot" cx={tally.score * W} cy="7" r="4.5" />
    </svg>
  </span>
  {#if kind === "few"}<span class="ins-tag">{m.insights.fewGames}</span>{/if}
{/if}
