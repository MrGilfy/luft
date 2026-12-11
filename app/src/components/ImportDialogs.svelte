<script lang="ts">
  // Dialogs of the PGN import: "Which player are you?" and the list of skipped games.
  // Only ever shown in the training area, never over the play view.
  import { onMount } from "svelte";
  import { games } from "../lib/games.svelte";
  import { fmt, m } from "../lib/i18n";
  import { settings } from "../lib/settings.svelte";

  let { showDetails = $bindable(false) }: { showDetails?: boolean } = $props();

  const asking = $derived(games.imports.step === "asking" ? games.imports : null);
  const report = $derived(games.imports.step === "done" ? games.imports.report : null);

  /** The chosen name, null for "none of them", undefined while nothing is chosen: no name is
   *  preselected, a wrong side would mislabel every imported game. */
  let choice = $state<string | null | undefined>(undefined);
  let remember = $state(true);
  let dialog = $state<HTMLDivElement>();

  $effect(() => {
    if (asking) choice = undefined;
  });
  $effect(() => {
    if ((asking || showDetails) && dialog) dialog.querySelector<HTMLElement>("input, button.primary, button")?.focus();
  });

  async function confirm() {
    if (!asking || choice === undefined) return;
    const remembered = remember && choice !== null;
    await games.runImport(asking.paths, choice, remembered);
    if (remembered) await settings.reload();
  }

  function close() {
    if (asking) games.cancelImport();
    showDetails = false;
  }

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && (asking || showDetails)) {
        e.preventDefault();
        close();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

{#if asking}
  <div class="scrim">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="who-title" bind:this={dialog}>
      <div class="dialog-head"><h2 id="who-title">{m.pgn.whoTitle}</h2></div>
      <div class="dialog-body">
        <p>{fmt(m.pgn.whoBody, { n: asking.inspection.games })}</p>
        <div class="choices" role="radiogroup" aria-label={m.pgn.whoTitle}>
          {#each asking.inspection.names as name (name.name)}
            <label class="choice">
              <input type="radio" name="me" value={name.name} bind:group={choice} />
              <span class="who-name">{name.name}</span>
              <span class="n">{fmt(m.pgn.whoGames, { n: name.games })}</span>
            </label>
          {/each}
          <label class="choice">
            <input type="radio" name="me" value={null} bind:group={choice} />
            <span>{m.pgn.whoNone}</span>
          </label>
        </div>
        <label class="remember">
          <input type="checkbox" bind:checked={remember} disabled={choice == null} />{m.pgn.remember}
        </label>
      </div>
      <div class="dialog-foot">
        <button class="btn md ghost" onclick={close}>{m.pgn.cancel}</button>
        <button class="btn md primary" disabled={choice === undefined} title={choice === undefined ? m.pgn.chooseFirst : undefined} onclick={confirm}>{fmt(m.pgn.import, { n: asking.inspection.games })}</button>
      </div>
    </div>
  </div>
{:else if showDetails && report}
  <div class="scrim">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="details-title" bind:this={dialog}>
      <div class="dialog-head"><h2 id="details-title">{m.pgn.detailsTitle}</h2></div>
      <div class="dialog-body">
        <ul class="problems">
          {#each report.problems as p, i (i)}
            <li>
              {p.game > 0
                ? fmt(m.pgn.problemGame, { file: p.file, n: p.game, reason: p.reason })
                : fmt(m.pgn.problemFile, { file: p.file, reason: p.reason })}
            </li>
          {/each}
        </ul>
        {#if report.skipped > report.problems.length}
          <p class="more">{fmt(m.pgn.moreProblems, { n: report.skipped - report.problems.length })}</p>
        {/if}
      </div>
      <div class="dialog-foot">
        <button class="btn md primary" onclick={close}>{m.pgn.close}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .problems {
    margin: 0;
    padding: 0 0 0 var(--space-4);
    max-height: 50vh;
    overflow-y: auto;
    font-size: var(--text-md);
    user-select: text;
  }
  .problems li + li {
    margin-top: var(--space-1);
  }
  .more {
    color: var(--muted);
    margin-top: var(--space-2);
  }
</style>
