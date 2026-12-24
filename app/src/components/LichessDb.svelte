<script lang="ts">
  // Settings → Lichess puzzles: download on request (resumable, paused while Play is
  // open), import progress, what is installed, the update check and removing it.
  import { onMount } from "svelte";
  import { ago, count, fileDate, megabytes } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type LichessDbStatus } from "../lib/ipc";

  let status = $state<LichessDbStatus | null>(null);
  let confirming = $state(false);
  let error = $state<string | null>(null);

  onMount(() => {
    void ipc.lichessDbStatus().then((s) => (status = s));
    const off = ipc.onLichessDbStatus((s) => (status = s));
    return () => void off.then((f) => f());
  });

  const t = m.lichessDb;
  const busy = $derived(status !== null && ["checking", "downloading", "paused", "importing"].includes(status.phase));
  const working = $derived(status !== null && ["downloading", "paused", "importing"].includes(status.phase));
  /** The newer file's date and size, as far as the server names them. */
  const newer = $derived.by(() => {
    const u = status?.update;
    if (!u) return "";
    const facts = [fileDate(u.file_date), u.size ? fmt(t.updateSize, { size: megabytes(u.size) }) : null].filter(Boolean);
    return facts.length ? fmt(t.updateAvailable, { facts: facts.join(", ") }) : t.updateAvailablePlain;
  });
  const percent = $derived.by(() => {
    if (!status) return 0;
    if (status.phase === "importing" && status.total) return (status.import_read / status.total) * 100;
    return status.total ? (status.downloaded / status.total) * 100 : 0;
  });
  /** What happens, then its numbers muted beside it (structure instead of "·"). */
  const line = $derived.by((): { main: string; rest: string | null } => {
    if (!status) return { main: "", rest: null };
    switch (status.phase) {
      case "downloading":
        return { main: t.downloading, rest: fmt(t.downloaded, { done: megabytes(status.downloaded), total: status.total ? megabytes(status.total) : "?" }) };
      case "paused":
        return { main: t.paused, rest: null };
      case "importing":
        return { main: t.importing, rest: fmt(t.imported, { kept: count(status.kept) }) };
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
    await act(() => ipc.lichessDbRemove());
  }
</script>

<div class="ldb" aria-live="polite">
  {#if status?.installed}
    {@const i = status.installed}
    {@const date = fileDate(i.file_date)}
    <p class="ldb-line parts">
      <span><b class="num">{count(i.puzzles)}</b> {t.installedPuzzles}</span>
      {#if date}<span class="dim">{fmt(t.installedFile, { date })}</span>{/if}
      <span class="dim num">{fmt(t.installedSize, { size: megabytes(i.bytes) })}</span>
    </p>
    {#if status.update}
      <p class="note update">{newer}</p>
    {:else if status.checked_at && !busy}
      <p class="note">{fmt(t.checked, { when: ago(status.checked_at) })} {t.upToDate}</p>
    {/if}
  {:else}
    <p class="note">{t.size}</p>
    {#if status?.partial && !working}<p class="note">{fmt(t.partial, { size: megabytes(status.partial) })}</p>{/if}
  {/if}

  {#if working || status?.phase === "checking"}
    <p class="ldb-line progress-line parts">{line.main}{#if line.rest}<span class="dim num">{line.rest}</span>{/if}</p>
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
        <button class="btn sm" onclick={() => act(() => ipc.lichessDbStop())}>{t.stop}</button>
      {:else if !status?.installed}
        <button class="btn sm primary" disabled={busy} onclick={() => act(() => ipc.lichessDbDownload())}>{status?.partial ? t.resume : t.download}</button>
      {:else}
        {#if status.update}
          <button class="btn sm primary" disabled={busy} onclick={() => act(() => ipc.lichessDbDownload())}>{status.partial ? t.resume : t.update}</button>
        {/if}
        <button class="btn sm" disabled={busy} onclick={() => act(() => ipc.lichessDbCheck(true))}>{t.checkNow}</button>
        <button class="btn sm ghost" disabled={busy} onclick={() => (confirming = true)}>{t.remove}</button>
      {/if}
    </div>
  {/if}
  {#if status?.phase === "failed" && status.error}<p class="status-error note" role="alert">{fmt(t.failed, { error: status.error })}</p>{/if}
  {#if error}<p class="status-error note" role="alert">{fmt(t.failed, { error })}</p>{/if}
</div>

<style>
  .ldb {
    padding: var(--space-3) 0 var(--space-4);
  }
  .ldb-line {
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
  }
  .note {
    color: var(--muted);
    font-size: var(--text-md);
    margin-top: var(--space-1);
  }
  /* Parts of a line set apart by space, never by "·". */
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
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
