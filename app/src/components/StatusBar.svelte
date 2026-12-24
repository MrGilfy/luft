<script lang="ts">
  // Bottom of the game list: sync state per account (dot shape + words), the import's
  // progress and result; not there at all while there is nothing to report.
  import { onMount } from "svelte";
  import { ago, countdown, monthLabel } from "../lib/format";
  import { games } from "../lib/games.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { AccountSync } from "../lib/ipc";

  let { ondetails }: { ondetails: () => void } = $props();

  // Re-render relative times and the rate-limit countdown.
  let now = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  // When each account entered its rate-limit pause (the event carries only its length).
  const pausedSince = new Map<string, number>();
  $effect(() => {
    for (const a of games.sync.accounts) {
      const key = a.platform;
      if (a.phase === "paused" && !pausedSince.has(key)) pausedSince.set(key, Date.now());
      if (a.phase !== "paused") pausedSince.delete(key);
    }
  });

  /** One piece of an account's state: words, a count (the number bold, the word muted) or the
   *  months' progress as a small bar with "3/12". Structure instead of "·" (design system). */
  type Part = { text: string } | { n: number; word: string } | { done: number; total: number };

  function describe(a: AccountSync): Part[] {
    const site = m.sites[a.platform];
    const added = { n: a.added, word: m.sync.addedWord };
    switch (a.phase) {
      case "idle":
        return [{ text: a.last_finished_at ? fmt(m.sync.syncedAgo, { ago: ago(a.last_finished_at, now) }) : m.sync.neverSynced }];
      case "waiting":
        return [{ text: m.sync.waiting }];
      case "running": {
        if (a.step) return [{ text: monthLabel(a.step.label) }, { done: a.step.done + 1, total: a.step.total }, added];
        if (a.received > 0) return [{ n: a.received, word: m.sync.receivedWord }, added];
        return [{ text: m.sync.starting }, added];
      }
      case "paused": {
        const left = (a.paused_seconds ?? 60) - (now - (pausedSince.get(a.platform) ?? now)) / 1000;
        return [{ text: fmt(m.sync.paused, { site }) }, { text: fmt(m.sync.retrying, { time: countdown(left) }) }];
      }
      case "done":
        return [{ text: m.sync.done }, added];
      case "cancelled":
        return [{ text: m.sync.cancelled }, added];
      case "failed": {
        const kind = a.error?.kind ?? "unexpected";
        const messages: Record<string, string> = {
          cancelled: m.sync.errors.cancelled,
          "not-found": m.sync.errors.notFound,
          "rate-limited": m.sync.errors.rateLimited,
          network: m.sync.errors.network,
          unexpected: m.sync.errors.unexpected,
          store: m.sync.errors.store,
        };
        return [{ text: fmt(messages[kind] ?? m.sync.errors.unexpected, { site }) }];
      }
    }
  }

  const stateClass: Record<string, string> = { running: "busy", paused: "paused", failed: "error" };
  const failed = $derived(games.sync.accounts.some((a) => a.phase === "failed"));
  const imp = $derived(games.imports);
  /** Nothing to report: no bar, a row more for the games. */
  const quiet = $derived(!games.sync.running && !games.sync.accounts.length && !["importing", "done", "failed"].includes(imp.step));
</script>

{#if games.sync.running}
  {@const steps = games.sync.accounts.find((a) => a.phase === "running" && a.step)?.step}
  <div class="progress" aria-hidden="true">
    <i style:width={steps ? `${Math.round(((steps.done + 0.5) / Math.max(steps.total, 1)) * 100)}%` : "8%"}></i>
  </div>
{/if}
{#if !quiet}
<footer class="statusbar" aria-live="polite">
  {#if imp.step === "importing"}
    <span class="sync-item busy"><span class="state-dot"></span><span class="msg">{fmt(m.pgn.importing, { n: (imp.progress?.games ?? 0).toLocaleString("en-GB") })}</span></span>
  {:else if imp.step === "done"}
    <span class="notice">
      {#if imp.report.added + imp.report.duplicate + imp.report.skipped === 0}
        {m.pgn.nothing}
      {:else}
        <b>{fmt(m.pgn.result, { added: imp.report.added })}</b>
        <span>{imp.report.files === 1 ? m.pgn.resultFromOne : fmt(m.pgn.resultFrom, { files: imp.report.files })}</span>
        {#if imp.report.duplicate}<span class="gap">{fmt(m.pgn.resultDuplicate, { n: imp.report.duplicate })}</span>{/if}
        {#if imp.report.skipped}<span class="gap">{fmt(m.pgn.resultSkipped, { n: imp.report.skipped })}</span>{/if}
      {/if}
    </span>
    {#if imp.report.problems.length > 0}
      <button class="link-btn small" onclick={ondetails}>{m.pgn.details}</button>
    {/if}
  {:else if imp.step === "failed"}
    <span class="sync-item error"><span class="state-dot"></span><span class="msg">{imp.message}</span></span>
  {:else}
    {#each games.sync.accounts as a (a.platform)}
      <span class="sync-item {stateClass[a.phase] ?? ''}">
        <span class="state-dot"></span><b>{m.sites[a.platform]}</b>
        <span class="msg">
          <span class="who">{a.account}</span>
          {#each describe(a) as part, i (i)}
            {#if "done" in part}
              <span class="bar" role="img" aria-label={fmt(m.sync.month, { n: part.done, total: part.total })}><i style:width="{Math.round((part.done / Math.max(part.total, 1)) * 100)}%"></i></span>
              <span class="num step" aria-hidden="true">{part.done}/{part.total}</span>
            {:else if "n" in part}
              <span class="gap"><b class="num">{part.n.toLocaleString("en-GB")}</b> {part.word}</span>
            {:else}
              <span class="gap">{part.text}</span>
            {/if}
          {/each}
        </span>
      </span>
    {/each}
    {#if games.sync.running}
      <button class="link-btn small" onclick={() => games.cancelSync()}>{m.sync.cancel}</button>
    {:else if failed}
      <button class="link-btn small" onclick={() => games.syncNow()}>{m.sync.retry}</button>
    {/if}
  {/if}
</footer>
{/if}

<style>
  .small {
    font-size: var(--text-sm);
  }
</style>
