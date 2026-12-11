<script lang="ts">
  // Eval bar: White's share grows from the bottom (from the top when the board is flipped).
  // Without an evaluation it stays neutral.
  import { formatScore, formatScoreShort, winningChances, type Score } from "../lib/board/eval";
  import { m } from "../lib/i18n";

  let { score, orientation = "white" }: { score: Score | null; orientation?: "white" | "black" } = $props();
  const white = $derived(score ? (winningChances(score) + 1) / 2 : 0.5);
  const label = $derived(score ? formatScoreShort(score) : "");
  const full = $derived(score ? formatScore(score) : "");
</script>

<div class="evalbar" class:flipped={orientation === "black"} role="img" aria-label={full || m.review.noEval} title={full}>
  <div class="white" style:height="{(white * 100).toFixed(1)}%"></div>
  {#if label}<span class="label" class:on-white={white >= 0.5}>{label}</span>{/if}
</div>

<style>
  .evalbar {
    position: relative;
    height: 100%;
    border-radius: var(--evalbar-radius);
    background: var(--evalbar-black);
    overflow: hidden;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .white {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    background: var(--evalbar-white);
    transition: height var(--dur-eval) var(--ease-out);
  }
  .flipped .white {
    bottom: auto;
    top: 0;
  }
  .label {
    position: absolute;
    left: 0;
    right: 0;
    top: 4px;
    text-align: center;
    font: var(--weight-bold) 10px / 1 var(--font-num);
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.02em;
    white-space: nowrap;
    color: var(--evalbar-white);
  }
  .label.on-white {
    top: auto;
    bottom: 4px;
    color: var(--evalbar-black);
  }
  .flipped .label {
    top: auto;
    bottom: 4px;
  }
  .flipped .label.on-white {
    bottom: auto;
    top: 4px;
  }
</style>
