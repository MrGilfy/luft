<script lang="ts">
  // Small marks of the game list: result marker, source symbol (our own letters, never a
  // platform logo) and analysis state (shape and words, not color alone).
  import FileText from "@lucide/svelte/icons/file-text";
  import History from "@lucide/svelte/icons/history";
  import { m } from "../lib/i18n";
  import type { GameRow } from "../lib/ipc";

  let { kind, row }: { kind: "result" | "source" | "analysis"; row: GameRow } = $props();
  const ring = 2 * Math.PI * 6.5;
</script>

{#if kind === "result"}
  <!-- The same squares as the last games in Insights. -->
  {#if row.outcome}
    <span class="res-sq {row.outcome}" role="img" aria-label={m.games.outcomes[row.outcome]}><span>{row.outcome === "draw" ? "½" : m.games.outcomeLetter[row.outcome]}</span></span>
  {:else}
    <span class="res-sq none" role="img" aria-label={row.result}><span class="dash"></span></span>
  {/if}
{:else if kind === "source"}
  <span class="src" role="img" aria-label={m.games.sourceShort[row.source]} title={m.games.sourceShort[row.source]}>
    {#if row.source === "lichess"}L{:else if row.source === "chesscom"}C{:else}<FileText size={12} strokeWidth={2} aria-hidden="true" />{/if}
  </span>
{:else if row.analysis === "done" && row.user_accuracy !== null}
  <span class="review-state"><span class="acc">{row.user_accuracy.toFixed(1)}<small>%</small></span></span>
{:else if row.analysis === "outdated" && row.user_accuracy !== null}
  <span class="review-state outdated" title={m.review.analysis.outdated}>
    <span class="acc">{row.user_accuracy.toFixed(1)}<small>%</small></span><History size={13} strokeWidth={2} aria-label={m.review.analysis.outdated} />
  </span>
{:else if row.analysis === "running"}
  <span class="review-state running">
    <svg class="ring" viewBox="0 0 16 16" aria-hidden="true"><circle class="track" cx="8" cy="8" r="6.5" /><circle class="done" cx="8" cy="8" r="6.5" stroke-dasharray="{ring * 0.35} {ring}" /></svg>{m.review.analysis.running}
  </span>
{:else if row.analysis === "queued"}
  <span class="review-state queued"><svg class="ring" viewBox="0 0 16 16" aria-hidden="true"><circle class="track" cx="8" cy="8" r="6.5" /></svg>{m.review.analysis.queued}</span>
{:else if row.analysis === "failed"}
  <span class="review-state none"><span class="dash"></span>{m.review.analysis.failed}</span>
{:else}
  <span class="review-state none"><span class="dash"></span>{m.review.analysis.none}</span>
{/if}
