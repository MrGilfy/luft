<script lang="ts">
  // Which color: a small pawn of that color (our own drawing), never a square, which read as a
  // checkbox (owner, 2026-12-18). The one side-color mark everywhere (game list, Train list,
  // Learn as, the review's overview).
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

<!-- A letter of our own pawn font (design/system/fonts/luft-pawn.woff, tools/pawn-font): set like
     the text around it, so it stands on that text's baseline in every engine. It must sit inside
     the text it belongs to (the same element), never as an item of a flex row of its own. The
     glyph comes from the CSS (hollow or full by side and mode). -->
{#if text === null}
  <span class="side-pawn {side} {size}" aria-hidden="true"></span>
{:else}
  <span class="side-pawn {side} {size}" role="img" aria-label={text} title={text}></span>
{/if}
