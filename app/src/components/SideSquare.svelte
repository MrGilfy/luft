<script lang="ts">
  // Which color: a solid white or black square on a dark board square. The one side-color
  // component everywhere (game list, Train list, the prompts of Puzzles and Endgames, the review).
  import { fmt, m } from "../lib/i18n";
  import type { Side } from "../lib/ipc";

  let {
    side,
    label,
    size = "md",
  }: {
    side: Side;
    /** Read out and shown on hover; `null` when the text beside it already says the side.
     *  Default: "Played as White". */
    label?: string | null;
    size?: "sm" | "md" | "lg";
  } = $props();
  const text = $derived(label === undefined ? fmt(m.games.playedAs, { side: m.games.sides[side] }) : label);
</script>

{#if text === null}
  <span class="side-sq {side}" class:sm={size === "sm"} class:lg={size === "lg"} aria-hidden="true"></span>
{:else}
  <span class="side-sq {side}" class:sm={size === "sm"} class:lg={size === "lg"} role="img" aria-label={text} title={text}></span>
{/if}
