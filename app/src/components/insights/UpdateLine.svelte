<script lang="ts">
  // One quiet line while games still have an earlier version's rating: what the numbers rest on,
  // and "Update all" with its time. The newest games are rated again by themselves (as many as
  // new games are analyzed); the rest here, in the background, paused and resumed like any
  // analysis. Gone once every game has the new rating.
  import { analysis } from "../../lib/analysis.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { about } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import { insights, updateState } from "../../lib/insights.svelte";
  import { ipc, type OutdatedGames } from "../../lib/ipc";

  /** `timed`: the time left is said here, not already in the line above. */
  let { analyzed, outdated, timed = true }: { analyzed: number; outdated: OutdatedGames; timed?: boolean } = $props();

  const t = m.insights.update;
  const n = (v: number) => v.toLocaleString("en-GB");
  const state = $derived(updateState(outdated, analysis.status, engine.missing));
  // The queue's time is worked out anew with each game: right after "Update all" it does not hold
  // the games just added yet.
  const seconds = $derived(analysis.status.queued < outdated.waiting && outdated.ms !== null ? outdated.ms / 1000 : analysis.status.remaining_s);
  const left = $derived(timed && state === "running" && seconds !== null ? fmt(m.time.left, { time: about(seconds) }) : null);
</script>

{#if state !== "none"}
  <p class="ins-coverage">
    <span>{#if analyzed > 0}{fmt(t.based, { n: n(analyzed) })} {fmt(t.older, { n: n(outdated.games) })}{:else}{fmt(t.previous, { n: n(outdated.games) })}{/if}</span>
    {#if state === "ask"}
      <button class="btn sm" title={t.allTitle} onclick={() => insights.updateAll()}>{t.all}{#if outdated.ms !== null}, {about(outdated.ms / 1000)}{/if}</button>
    {:else if state === "held"}
      <button class="btn sm" title={m.review.queue.resume} onclick={() => ipc.analysisHold(false)}>{t.resume}</button>
    {:else if state === "running"}
      <span class="ins-running">{t.running}{#if left}<span class="dim">{left}</span>{/if}</span>
    {/if}
  </p>
{/if}
