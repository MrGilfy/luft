<script lang="ts">
  // Won / drawn / lost as one thin segmented bar (green, grey, red in a fixed order; the
  // numbers stand next to it or in its label).
  import { fmt, m } from "../../lib/i18n";
  import type { Tally } from "../../lib/ipc";

  let { tally, width = 120 }: { tally: Tally; width?: number } = $props();
  const parts = $derived(([["won", tally.won], ["drawn", tally.drawn], ["lost", tally.lost]] as const).filter(([, n]) => n > 0));
</script>

<span class="ins-wdl" style:width="{width}px" role="img" aria-label={fmt(m.insights.wdlLabel, { w: tally.won, d: tally.drawn, l: tally.lost })}>
  {#each parts as [key, n] (key)}<span class={key} style:flex-grow={n}></span>{/each}
</span>
