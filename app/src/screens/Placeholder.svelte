<script lang="ts">
  // Empty state of a training area that is not built yet. Puzzles depend on imported games,
  // so they say what is needed next (link an account) or what is linked.
  import { app, type Screen } from "../lib/app.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { Platform } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";

  let { screen }: { screen: Exclude<Screen, "play" | "settings" | "review"> } = $props();
  const text = $derived(m.placeholder[screen]);
  const needsGames = $derived(screen === "puzzles");
  const linked = $derived(
    (Object.entries(settings.value.accounts) as [Platform, string | null][])
      .filter((entry): entry is [Platform, string] => Boolean(entry[1]))
      .map(([platform, name]) => fmt(m.empty.accountOn, { name, site: m.sites[platform] })),
  );
</script>

<section class="empty" aria-label={text.title}>
  <h1>{text.title}</h1>
  <p>{text.body}</p>
  {#if needsGames}
    {#if linked.length === 0}
      <p class="next">{m.empty.linkFirst}</p>
      <div><button class="btn md primary" onclick={() => app.showSettings("accounts")}>{m.empty.linkAction}</button></div>
    {:else}
      <p class="next">{fmt(m.empty.linked, { accounts: linked.length === 2 ? fmt(m.empty.both, { first: linked[0], second: linked[1] }) : linked[0] })} {m.empty.puzzlesLater}</p>
    {/if}
  {/if}
</section>

<style>
  .empty {
    height: 100%;
    display: grid;
    place-content: center;
    text-align: center;
    gap: var(--space-3);
    padding: var(--space-8);
  }
  h1 {
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-display);
    letter-spacing: var(--tracking-display);
  }
  p {
    color: var(--muted);
    max-width: 42ch;
    margin: 0 auto;
  }
  .next {
    color: var(--text-2);
    margin-top: var(--space-3);
  }
</style>
