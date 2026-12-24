<script lang="ts">
  // Review: the whole game under the current move, in two columns with the evaluation after each
  // move. It takes the room the move leaves and scrolls on its own; a click goes to a move.
  import { tick } from "svelte";
  import Badge from "./Badge.svelte";
  import { HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { formatScore } from "../lib/board/eval";
  import { m } from "../lib/i18n";
  import { moveNumberOf } from "../lib/review-labels";
  import { review } from "../lib/review.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  const main = $derived(review.root ? review.mainline() : []);
  const at = $derived(review.anchorPly());
  const offset = $derived(review.root?.fen.split(" ")[1] === "b" ? 1 : 0);
  const rows = $derived(Math.ceil((main.length + offset) / 2));
  const marked = (c: string) => PROBLEMS.includes(c as MoveClass) || HIGHLIGHTS.includes(c as MoveClass);

  let box = $state<HTMLElement>();
  let shown = -1;
  /** Kept about a third down, so that what follows is in sight; no movement while it is in view. */
  function keep(again = false) {
    const mv = box?.querySelector<HTMLElement>("[aria-current=true]");
    if (!box || !mv) return;
    const top = mv.offsetTop - box.scrollTop;
    if (again || shown < 0 || top < 8 || top + mv.offsetHeight > box.clientHeight - 8) box.scrollTop = mv.offsetTop - box.clientHeight / 3;
    shown = at;
  }
  $effect(() => {
    void at;
    void tick().then(() => keep());
  });
  $effect(() => {
    if (!box) return;
    let last = 0;
    const watch = new ResizeObserver(() => {
      const h = box?.clientHeight ?? 0;
      if (Math.abs(h - last) > 60) keep(true);
      last = h;
    });
    watch.observe(box);
    return () => watch.disconnect();
  });
</script>

<div class="ml" bind:this={box} use:scrollEdge aria-label={m.review.moves} role="group">
  {#each { length: rows } as _, r (r)}
    <div class="ml-row">
      <span class="no num">{moveNumberOf(Math.max(1, 2 * r + 1 - offset))}</span>
      {#each [2 * r - offset, 2 * r + 1 - offset] as i, k (k)}
        {@const n = i >= 0 ? main[i] : undefined}
        {#if n}
          {@const x = review.moveReview(n)}
          {@const ev = review.evalAt(n)}
          <button class="ml-mv" aria-current={n.ply === at} onclick={() => review.reviewAt(n)}>
            <span class="san">{n.san}</span>{#if x && marked(x.class)}<Badge cls={x.class as MoveClass} />{/if}<span class="ev num">{ev ? formatScore(ev) : ""}</span>
          </button>
        {:else}<span></span>{/if}
      {/each}
    </div>
  {/each}
</div>
