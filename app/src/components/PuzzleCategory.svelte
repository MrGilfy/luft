<script lang="ts">
  // The switch at the top of the Puzzles panel: Puzzles | Endgames, as the panel's
  // title in the display face; the one not shown stays faint. Arrow keys move between them.
  import { m } from "../lib/i18n";
  import { puzzles, type Category } from "../lib/puzzles.svelte";

  const cats: Category[] = ["puzzles", "endgames"];

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const next = cats[(cats.indexOf(puzzles.category) + 1) % cats.length];
    puzzles.setCategory(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLButtonElement>(`[data-cat="${next}"]`)?.focus();
  }
</script>

<h1 class="visually-hidden">{m.puzzles.category[puzzles.category]}</h1>
<div class="pz-cats" role="tablist" aria-label={m.puzzles.category.label} tabindex="-1" {onkeydown}>
  {#each cats as c (c)}
    <button
      role="tab"
      data-cat={c}
      aria-selected={puzzles.category === c}
      tabindex={puzzles.category === c ? 0 : -1}
      onclick={() => puzzles.setCategory(c)}
    >{m.puzzles.category[c]}</button>
  {/each}
</div>
