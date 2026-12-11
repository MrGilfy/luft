<script lang="ts">
  // One platform account: link by username (checked with one public request), or unlink.
  import { fmt, m } from "../lib/i18n";
  import { ipc, type AccountError, type AccountErrorKind, type Platform } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";

  let { platform }: { platform: Platform } = $props();

  const site = $derived(m.sites[platform]);
  const linked = $derived(settings.value.accounts[platform]);
  const inputId = $derived(`account-${platform}`);

  let name = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  const messages: Record<AccountErrorKind, string> = {
    "invalid-name": m.accounts.errors.invalidName,
    "not-found": m.accounts.errors.notFound,
    closed: m.accounts.errors.closed,
    "rate-limited": m.accounts.errors.rateLimited,
    network: m.accounts.errors.network,
    unexpected: m.accounts.errors.unexpected,
  };

  function describe(e: unknown): string {
    const kind = (e as AccountError | undefined)?.kind;
    return fmt(kind && kind in messages ? messages[kind] : m.accounts.errors.unexpected, { site });
  }

  async function link(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !name.trim()) return;
    busy = true;
    error = null;
    try {
      const account = await ipc.accountVerify(platform, name.trim());
      if (account) {
        await settings.update((s) => (s.accounts[platform] = account.username));
        name = "";
        // Bring in the new account's games right away (accounts synced within the hour are skipped).
        void ipc.syncStart(true);
      }
    } catch (e) {
      error = describe(e);
    } finally {
      busy = false;
    }
  }

  function unlink() {
    error = null;
    void settings.update((s) => (s.accounts[platform] = null));
  }
</script>

<div class="account">
  <label class="site" for={inputId}>{site}</label>
  {#if linked}
    <span class="state status-ok">{fmt(m.accounts.linked, { name: linked })}</span>
    <button class="btn sm ghost" onclick={unlink}>{m.accounts.unlink}</button>
  {:else}
    <form onsubmit={link}>
      <input
        id={inputId}
        class="field"
        type="text"
        autocomplete="off"
        spellcheck="false"
        maxlength="30"
        placeholder={m.accounts.placeholder}
        aria-label={fmt(m.accounts.usernameOn, { site })}
        aria-invalid={error ? "true" : undefined}
        aria-describedby={error ? `${inputId}-error` : undefined}
        bind:value={name}
        disabled={busy}
      />
      <button class="btn md" type="submit" disabled={busy || !name.trim()}>
        {busy ? m.accounts.checking : m.accounts.link}
      </button>
    </form>
  {/if}
  {#if error}
    <p id="{inputId}-error" class="error status-error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .account {
    display: grid;
    grid-template-columns: 7.5rem 1fr auto;
    align-items: center;
    column-gap: var(--space-4);
    min-height: var(--control-lg);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--line);
  }
  .account:last-child {
    border-bottom: 0;
  }
  .site {
    font-weight: var(--weight-bold);
  }
  form {
    grid-column: 2 / 4;
    display: flex;
    gap: var(--space-2);
  }
  form .field {
    flex: 1;
    max-width: 18rem;
  }
  .state {
    font-weight: var(--weight-semibold);
  }
  .error {
    grid-column: 2 / 4;
    margin-top: var(--space-2);
    font-size: var(--text-md);
  }
  button:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
