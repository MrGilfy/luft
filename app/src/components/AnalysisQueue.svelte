<script lang="ts">
  // Background analysis in the sidebar: what runs and how much waits, with pause / resume and
  // stop. Hidden when nothing waits. An opened game is analyzed even while paused or stopped.
  // With nothing left to analyze it shows the puzzle search the same way.
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import { onMount } from "svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { app } from "../lib/app.svelte";
  import { about } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc } from "../lib/ipc";
  import { layout } from "../lib/layout.svelte";

  onMount(() => analysis.start());

  const s = $derived(analysis.status);
  const puzzles = $derived(s.state === "puzzles");
  const busy = $derived((s.state === "running" || puzzles) && !s.held);
  const shown = $derived(s.state === "no-engine" || (s.queued > 0 && ["running", "puzzles", "paused", "idle"].includes(s.state)));
  const playPaused = $derived(s.state === "paused" && !s.held);
  const title = $derived(
    s.state === "no-engine"
      ? m.review.queue.noEngine
      : playPaused
        ? m.review.queue.play
        : s.held
          ? s.queued === 1 ? m.review.queue.heldOne : fmt(m.review.queue.held, { n: s.queued })
          : puzzles
            ? m.review.queue.puzzles
            : s.queued === 1 ? m.review.queue.analyzingOne : fmt(m.review.queue.analyzing, { n: s.queued }),
  );
  /** The time left for the whole queue once a measured speed exists; otherwise this game's positions. */
  const left = $derived(busy && s.remaining_s !== null && (puzzles || s.queued > 1) ? fmt(m.time.left, { time: about(s.remaining_s) }) : null);
  const positions = $derived(fmt(puzzles ? m.review.queue.puzzleProgress : m.review.queue.progress, { done: s.done, total: s.total || "…" }));
  const pct = $derived(busy && s.total ? Math.round((s.done / s.total) * 100) : 0);
  // In the icon rail the title and the time left are hidden: the tooltip says them.
  const railTip = $derived(layout.rail ? [title, busy ? (left ?? positions) : null].filter(Boolean).join("\n") : undefined);
</script>

{#if shown}
  <section class="queue" class:busy aria-label={m.review.queue.label} aria-live="polite" title={railTip}>
    {#if s.state === "no-engine"}
      <!-- The way to fix it, right where the problem shows. -->
      <button class="q-head q-link" title={m.review.queue.noEngineHint} onclick={() => app.showSettings("engine")}><span class="state-dot" aria-hidden="true"></span><span class="q-title">{title}</span></button>
    {:else}
      <div class="q-head"><span class="state-dot" aria-hidden="true"></span><span class="q-title" title={playPaused ? m.review.queue.playHint : undefined}>{title}</span></div>
    {/if}
    {#if busy}
      <div class="q-bar" aria-hidden="true"><i style:width="{pct}%"></i></div>
    {/if}
    {#if s.state !== "no-engine"}
      <div class="q-foot">
        <span class="q-sub" title={left ? positions : undefined}>{#if busy}{left ?? positions}{/if}</span>
        <button class="btn icon-sm" title={s.held ? m.review.queue.resume : m.review.queue.pause} aria-label={s.held ? m.review.queue.resume : m.review.queue.pause} onclick={() => ipc.analysisHold(!s.held)}>
          {#if s.held}<Play size={14} strokeWidth={2} aria-hidden="true" />{:else}<Pause size={14} strokeWidth={2} aria-hidden="true" />{/if}
        </button>
        <button class="btn icon-sm" title={m.review.queue.stop} aria-label={m.review.queue.stop} onclick={() => ipc.analysisStop()}>
          <Square size={13} strokeWidth={2} aria-hidden="true" />
        </button>
      </div>
    {/if}
  </section>
{/if}
