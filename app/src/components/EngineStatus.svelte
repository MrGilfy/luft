<script lang="ts">
  // Which engine is used and whether it answers via UCI; choose a file or search again.
  // `compact` (the setup's last step): a found engine is one line with "Change"; the path and the
  // buttons show after it, or right away when no engine answers.
  import { engine } from "../lib/engine.svelte";
  import FilePath from "./FilePath.svelte";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type EngineError, type EngineErrorKind } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";

  let { compact = false }: { compact?: boolean } = $props();
  let changing = $state(false);
  const chosen = $derived(settings.value.engine.path !== null);
  const status = $derived(engine.status);
  let pickError = $state<string | null>(null);

  const reasons: Record<EngineErrorKind, string> = {
    "not-found": m.engine.errors.notFound,
    start: m.engine.errors.start,
    "not-uci": m.engine.errors.notUci,
    timeout: m.engine.errors.timeout,
  };

  function describe(error: EngineError): string {
    return fmt(reasons[error.kind] ?? m.engine.errors.notUci, { detail: error.detail ?? "" });
  }

  async function choose() {
    pickError = null;
    const exe = engine.install === "windows" ? { name: m.engine.programFiles, extensions: ["exe"] } : undefined;
    const path = await ipc.pickFile(m.engine.chooseTitle, exe);
    if (!path) return;
    const error = await engine.choose(path);
    if (error) {
      const file = path.split(/[\\/]/).pop() ?? path;
      pickError = fmt(m.engine.pickedInvalid, { file, reason: describe(error) });
    }
  }

  function searchAgain() {
    pickError = null;
    void (chosen ? engine.useAutomatic() : engine.check());
  }
</script>

<div class="engine" aria-live="polite">
  {#if status.state === "checking" || status.state === "idle"}
    <p class="status muted">{m.engine.checking}</p>
  {:else if status.state === "ok"}
    <p class="status found">
      <span class="name">{status.info.name}</span>
      <span class="how">{chosen ? m.engine.chosen : m.engine.auto}</span>
      {#if compact && !changing}<button class="btn sm ghost change" onclick={() => (changing = true)}>{m.engine.change}</button>{/if}
    </p>
    {#if !compact || changing}<p class="path"><FilePath path={status.info.path} /></p>{/if}
  {:else if status.error.kind === "not-found" && !chosen}
    <!-- Not an error on a first start: say what is missing, what needs it and what works without. -->
    <p class="status">{m.engine.notFound[engine.install]}</p>
    <p class="needs">{m.engine.needs}</p>
  {:else}
    <p class="status status-error">{describe(status.error)}</p>
    {#if settings.value.engine.path}<p class="path"><FilePath path={settings.value.engine.path} /></p>{/if}
  {/if}

  {#if !compact || changing || status.state !== "ok"}
  <div class="actions">
    <button class="btn sm" onclick={choose}>{m.engine.choose}</button>
    <button class="btn sm ghost" onclick={searchAgain} disabled={status.state === "checking"}>
      {chosen ? m.engine.useAutomatic : m.engine.searchAgain}
    </button>
  </div>
  {/if}
  {#if pickError}<p class="status-error pick" role="alert">{pickError}</p>{/if}
</div>

<style>
  .engine {
    padding: var(--space-3) 0 var(--space-4);
    border-bottom: 1px solid var(--line);
  }
  .engine:last-child {
    border-bottom: 0;
  }
  /* Not `.line`: that is the engine lines' class in the design system (with a negative margin). */
  .status {
    font-weight: var(--weight-semibold);
  }
  .needs {
    color: var(--text-2);
    margin-top: var(--space-1);
    max-width: 60ch;
  }
  .found {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }
  .name {
    font-weight: var(--weight-bold);
  }
  .how {
    color: var(--muted);
    font-weight: var(--weight-regular);
  }
  .change {
    margin-left: auto;
  }
  .muted {
    color: var(--muted);
    font-weight: var(--weight-regular);
  }
  .path {
    color: var(--muted);
    font-size: var(--text-sm);
    margin-top: var(--space-1);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
  .pick {
    margin-top: var(--space-2);
    font-size: var(--text-md);
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
