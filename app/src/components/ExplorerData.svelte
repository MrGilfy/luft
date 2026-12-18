<script lang="ts">
  // Settings → Openings: the explorer's data. Downloaded on request (resumable, paused while Play
  // is open, its checksum checked before it is used); newer data only looked for on "Check for new
  // data"; removed at any time.
  import { onMount } from "svelte";
  import { ago, count, megabytes, monthLabel } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type ExplorerStatus } from "../lib/ipc";

  let status = $state<ExplorerStatus | null>(null);
  let confirming = $state(false);
  let error = $state<string | null>(null);

  onMount(() => {
    void ipc.explorerStatus().then((s) => (status = s));
    const off = ipc.onExplorerStatus((s) => (status = s));
    return () => void off.then((f) => f());
  });

  const t = m.explorer;
  const busy = $derived(status !== null && ["checking", "downloading", "paused", "verifying"].includes(status.phase));
  const working = $derived(status !== null && ["downloading", "paused", "verifying"].includes(status.phase));
  const percent = $derived(status?.total ? (status.downloaded / status.total) * 100 : 0);
  const month = (mo: string) => monthLabel(mo.replace("-", "/"));
  const line = $derived.by((): { main: string; rest: string | null } => {
    if (!status) return { main: "", rest: null };
    switch (status.phase) {
      case "downloading":
        return { main: t.downloading, rest: fmt(t.downloaded, { done: megabytes(status.downloaded), total: status.total ? megabytes(status.total) : "?" }) };
      case "paused":
        return { main: t.pausedPlay, rest: null };
      case "verifying":
        return { main: t.verifying, rest: null };
      case "checking":
        return { main: t.checking, rest: null };
      default:
        return { main: "", rest: null };
    }
  });

  async function act(f: () => Promise<unknown>) {
    error = null;
    try {
      await f();
    } catch (e) {
      error = String(e);
    }
  }

  async function remove() {
    confirming = false;
    await act(() => ipc.explorerRemove());
  }
</script>

<div class="exd" aria-live="polite">
  {#if status?.installed}
    {@const i = status.installed}
    <p class="exd-line parts">
      <span>{fmt(t.installedMonth, { month: i.month ? month(i.month) : "?" })}{#if i.note}<span class="dim"> ({i.note})</span>{/if}</span>
      {#if i.games}<span class="dim num">{fmt(t.installedGames, { games: count(i.games) })}</span>{/if}
      <span class="dim num">{fmt(t.installedSize, { size: megabytes(i.bytes) })}</span>
    </p>
    {#if i.newer}<p class="note">{t.newerInstalled}</p>{/if}
    {#if i.damaged}<p class="note status-error">{fmt(t.damaged, { error: i.damaged })}</p>{/if}
  {:else}
    <p class="note">{t.size}</p>
    {#if status?.partial && !working}<p class="note">{fmt(t.partial, { size: megabytes(status.partial) })}</p>{/if}
  {/if}

  {#if status?.remote && !busy}
    {@const r = status.remote}
    {#if r.needs_update}
      <p class="note">{t.needsUpdate}</p>
    {:else if r.newer_data && status.installed}
      <p class="note update">{fmt(t.available, { month: month(r.month), size: megabytes(r.size) })}</p>
    {:else if status.installed && status.checked_at}
      <p class="note">{fmt(t.upToDate, { when: ago(status.checked_at) })}</p>
    {/if}
  {/if}

  {#if busy}
    <p class="exd-line progress-line parts">{line.main}{#if line.rest}<span class="dim num">{line.rest}</span>{/if}</p>
    {#if working}<div class="bar" aria-hidden="true"><i style="width: {percent}%"></i></div>{/if}
  {/if}

  {#if confirming && status?.installed}
    <p class="note">{fmt(t.removeConfirm, { size: megabytes(status.installed.bytes) })}</p>
    <div class="actions">
      <button class="btn sm danger" onclick={remove}>{t.remove}</button>
      <button class="btn sm ghost" onclick={() => (confirming = false)}>{t.cancel}</button>
    </div>
  {:else}
    <div class="actions">
      {#if working}
        <button class="btn sm" onclick={() => act(() => ipc.explorerStop())}>{t.stop}</button>
      {:else if !status?.installed}
        <button class="btn sm primary" disabled={busy} onclick={() => act(() => ipc.explorerDownload())}>{status?.partial ? t.resume : t.download}</button>
      {:else}
        {#if status.remote?.newer_data && !status.remote.needs_update}
          <button class="btn sm primary" disabled={busy} onclick={() => act(() => ipc.explorerDownload())}>{status.partial ? t.resume : t.update}</button>
        {/if}
        <button class="btn sm" disabled={busy} onclick={() => act(() => ipc.explorerCheck())}>{t.check}</button>
        <button class="btn sm ghost" disabled={busy} onclick={() => (confirming = true)}>{t.remove}</button>
      {/if}
    </div>
  {/if}
  <!-- A failed download, and a failed "Check for new data" (which leaves the phase idle). -->
  {#if status?.error && !busy}<p class="status-error note" role="alert">{fmt(t.failed, { error: status.error })}</p>{/if}
  {#if error}<p class="status-error note" role="alert">{fmt(t.failed, { error })}</p>{/if}
</div>

<style>
  .exd {
    padding: var(--space-3) 0 var(--space-4);
  }
  .exd-line {
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
  }
  .note {
    color: var(--muted);
    font-size: var(--text-md);
    margin-top: var(--space-1);
  }
  .parts {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--space-3);
  }
  .note.update {
    color: var(--text-2);
  }
  .progress-line {
    margin-top: var(--space-3);
  }
  .bar {
    height: 3px;
    border-radius: 2px;
    background: var(--line);
    margin-top: var(--space-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--accent-text);
    transition: width var(--dur-base) var(--ease-out);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
</style>
