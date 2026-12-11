<script lang="ts">
  // Wherever something needs an engine and there is none: what is missing here, how to fix it
  // (it depends on the packaging: the Flatpak brings its own Stockfish), and the way there.
  import { app } from "../lib/app.svelte";
  import { engine } from "../lib/engine.svelte";
  import { m } from "../lib/i18n";

  let { lead }: { lead: string } = $props();

  const chosenBroken = $derived(engine.status.state === "error" && engine.status.error.kind !== "not-found");
  const fix = $derived(chosenBroken ? m.engine.missing.fixChosen : m.engine.missing.fix[engine.install]);
</script>

<div class="engine-missing" role="status">
  <p class="lead">{lead}</p>
  <p class="fix">{fix}</p>
  <button class="link-btn" onclick={() => app.showSettings("engine")}>{m.engine.missing.open}</button>
</div>

<style>
  .engine-missing {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
  }
  .lead {
    color: var(--text);
    font-weight: var(--weight-semibold);
  }
  .fix {
    color: var(--text-2);
    margin-bottom: var(--space-1);
  }
</style>
