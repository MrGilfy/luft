<script lang="ts">
  // Endgame tables: the drill tables and, in Settings, all tables with up to 5 pieces and
  // your own folder. Downloaded only on request (one file at a time, resumable, paused while
  // Play is open, each file checked); the progress shows in place of the button.
  import { onMount } from "svelte";
  import FilePath from "./FilePath.svelte";
  import { endgames } from "../lib/endgames.svelte";
  import { megabytes } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type TableSetState } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";

  /** `pack`: the first visit on the Endgames screen; `settings`: both sets and the folder. */
  let { view = "settings" }: { view?: "pack" | "settings" } = $props();

  let error = $state<string | null>(null);

  onMount(() => {
    void endgames.loadTables();
    return endgames.watchTables();
  });

  const t = m.endgameTables;
  const s = $derived(endgames.tables);
  const busy = $derived(s?.phase === "downloading" || s?.phase === "paused");
  const percent = $derived(s && s.bytes_total ? (s.bytes_done / s.bytes_total) * 100 : 0);
  /** The download's state, then its sizes and files as muted parts (structure instead of "·"). */
  const progress = $derived.by((): { main: string; rest: string[] } => {
    if (!s) return { main: "", rest: [] };
    if (s.phase === "paused") return { main: t.paused, rest: [] };
    return {
      main: t.downloading,
      rest: [fmt(t.downloaded, { done: megabytes(s.bytes_done), total: megabytes(s.bytes_total) }), fmt(t.fileOf, { i: Math.min(s.files_done + 1, s.files_total), n: s.files_total })],
    };
  });

  function setText(set: TableSetState): string {
    if (set.present === set.files) return t.complete;
    if (set.present === 0) return t.none;
    return fmt(t.missing, { n: set.present, m: set.files });
  }

  async function act(f: () => Promise<unknown>) {
    error = null;
    try {
      await f();
    } catch (e) {
      error = String(e);
    }
  }

  async function chooseFolder() {
    const folder = await ipc.pickFolder(t.chooseTitle);
    if (!folder) return;
    await settings.update((x) => (x.endgames.folder = folder));
    await act(() => endgames.load());
  }

  async function clearFolder() {
    await settings.update((x) => (x.endgames.folder = null));
    await act(() => endgames.load());
  }
</script>

{#snippet set(which: "pack" | "full", st: TableSetState)}
  {@const here = st.present === st.files}
  <div class="eg-set">
    {#if view === "settings"}
      <div class="eg-set-name">
        {which === "pack" ? t.pack : t.full}
        <span class="sub">{which === "pack" ? t.packHint : t.fullHint}</span>
      </div>
    {/if}
    <p class="eg-set-state parts"><span class="num">{megabytes(st.bytes)}</span><span>{setText(st)}</span></p>
    {#if busy && s?.set === which}
      <p class="eg-set-state progress-line parts">{progress.main}{#each progress.rest as part (part)}<span class="dim num">{part}</span>{/each}</p>
      <div class="bar" aria-hidden="true"><i style="width: {percent}%"></i></div>
      <div class="actions"><button class="btn sm" onclick={() => act(() => ipc.endgameTablesStop())}>{t.stop}</button></div>
    {:else if !here}
      <div class="actions">
        <button class="btn {view === 'pack' ? 'md' : 'sm'}" class:primary={which === "pack"} disabled={busy} onclick={() => act(() => ipc.endgameTablesDownload(which))}>
          {st.present > 0 ? t.resume : t.download}
        </button>
      </div>
    {/if}
  </div>
{/snippet}

<div class="eg-tables" aria-live="polite">
  {#if s}
    {@render set("pack", s.pack)}
    {#if view === "settings"}
      {@render set("full", s.full)}
      <div class="eg-set">
        <div class="eg-set-name">
          {t.folder}
          <span class="sub">{t.folderHint}</span>
        </div>
        {#if s.folder}
          <p class="eg-folder parts"><FilePath class="path" path={s.folder} /><span class="dim num">{s.folder_files ? fmt(t.folderFiles, { n: s.folder_files }) : t.folderEmpty}</span></p>
        {:else}
          <p class="eg-set-state">{t.folderNone}</p>
        {/if}
        <div class="actions">
          <button class="btn sm" disabled={busy} onclick={chooseFolder}>{t.choose}</button>
          {#if s.folder}<button class="btn sm ghost" disabled={busy} onclick={clearFolder}>{t.clear}</button>{/if}
        </div>
      </div>
    {/if}
    {#if s.phase === "failed" && s.error}<p class="status-error note" role="alert">{fmt(t.failed, { error: s.error })}</p>{/if}
  {/if}
  {#if error}<p class="status-error note" role="alert">{fmt(t.failed, { error })}</p>{/if}
</div>

<style>
  .eg-tables {
    display: grid;
    gap: var(--space-4);
    padding: var(--space-3) 0 var(--space-4);
  }
  .eg-set-name {
    font-weight: var(--weight-semibold);
  }
  .eg-set-name .sub {
    display: block;
    color: var(--muted);
    font-size: var(--text-md);
    font-weight: var(--weight-regular);
    margin-top: 2px;
  }
  .eg-set-state,
  .eg-folder {
    color: var(--text-2);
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
  .eg-folder :global(.path) {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }
  .progress-line {
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    margin-top: var(--space-2);
  }
  .note {
    font-size: var(--text-md);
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
