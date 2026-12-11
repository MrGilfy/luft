<script lang="ts">
  // First start: link accounts, check the engine, done. No tour; everything is optional.
  import { onMount } from "svelte";
  import AccountField from "../components/AccountField.svelte";
  import BrandMark from "../components/BrandMark.svelte";
  import EngineStatus from "../components/EngineStatus.svelte";
  import { engine } from "../lib/engine.svelte";
  import { fmt, m } from "../lib/i18n";
  import { settings } from "../lib/settings.svelte";
  import { update } from "../lib/update.svelte";

  onMount(() => {
    void engine.check();
  });

  function finish() {
    void settings.update((s) => (s.onboarded = true));
  }
</script>

<section class="welcome" aria-labelledby="welcome-title">
  <div class="column">
    <div class="brand"><BrandMark />{m.app.name}</div>
    <h1 id="welcome-title">{fmt(m.welcome.title, { app: m.app.name })}</h1>
    <p class="intro">{m.welcome.intro}</p>

    <div class="group">
      <h2 class="label">{m.accounts.title}</h2>
      <AccountField platform="chesscom" />
      <AccountField platform="lichess" />
    </div>

    <div class="group">
      <h2 class="label">{m.engine.title}</h2>
      <EngineStatus />
    </div>

    {#if engine.install === "windows"}
      <!-- Asked once; until it is answered Luft does not ask GitHub. The Flatpak and the Linux
           packages leave updates to their package manager. -->
      <div class="group">
        <h2 class="label">{m.welcome.updates.title}</h2>
        <div class="updates">
          <div>
            <p class="question" id="update-question">{m.welcome.updates.question}</p>
            <p class="hint">{m.welcome.updates.hint}</p>
          </div>
          <div class="seg" role="group" aria-labelledby="update-question">
            <button aria-pressed={settings.value.updates.check === true} onclick={() => void update.consent(true)}>{m.welcome.updates.yes}</button>
            <button aria-pressed={settings.value.updates.check === false} onclick={() => void update.consent(false)}>{m.welcome.updates.no}</button>
          </div>
        </div>
      </div>
    {/if}

    <p class="note">{m.welcome.fairPlay}</p>

    <div class="foot">
      <button class="btn primary" onclick={finish}>{m.welcome.start}</button>
    </div>
  </div>
</section>

<style>
  .welcome {
    height: 100%;
    overflow-y: auto;
    background: var(--bg);
  }
  .column {
    max-width: 640px;
    margin: 0 auto;
    padding: var(--space-12) var(--space-8) var(--space-10);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-weight: var(--weight-heavy);
    font-size: var(--text-lg);
    margin-bottom: var(--space-10);
  }
  h1 {
    font: var(--weight-semibold) var(--text-3xl) / var(--leading-tight) var(--font-display);
    letter-spacing: var(--tracking-display);
  }
  .intro {
    color: var(--text-2);
    margin: var(--space-3) 0 var(--space-8);
    max-width: 56ch;
  }
  .group {
    border-top: 1px solid var(--line);
    padding-top: var(--space-4);
    margin-bottom: var(--space-8);
  }
  .updates {
    display: flex;
    align-items: flex-start;
    gap: var(--space-6);
    margin-top: var(--space-3);
  }
  .question {
    font-weight: var(--weight-semibold);
  }
  .hint {
    color: var(--muted);
    font-size: var(--text-md);
    margin-top: var(--space-1);
    max-width: 52ch;
  }
  .note {
    color: var(--muted);
    font-size: var(--text-md);
    max-width: 56ch;
  }
  .foot {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }
</style>
