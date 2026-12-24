<script lang="ts">
  // Playing on from a mistake, in the review's panel: the goal, which of the 8 moves it is, a move
  // taken back with the reason, and the end. No evaluation and no engine lines while it runs, they
  // would give the solution away.
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import Coach from "./Coach.svelte";
  import { formatScore } from "../lib/board/eval";
  import { termNote } from "../lib/coach";
  import type { Sentence } from "../lib/explain";
  import { fmt, m } from "../lib/i18n";
  import { MOVES, playOn } from "../lib/playOn.svelte";
  import { lineLabels, moveLabel } from "../lib/review-labels";

  const t = m.review.playOn;
  const ex = $derived(playOn.exercise);
  const r = $derived(playOn.phase === "done" ? playOn.result : null);
  const n = $derived(playOn.number());
  const done = $derived(playOn.done());
  const labels = $derived(playOn.moves.length ? lineLabels(playOn.moves[0].ply - 1, playOn.moves.map((x) => x.san ?? "")) : []);
  const at = $derived(playOn.phase === "done" ? playOn.at : playOn.moves.length - 1);
</script>

{#snippet sentence(s: Sentence)}
  {#each s.segments as seg, k (k)}{#if seg.term}<span class="term" title={termNote(seg.term)}>{seg.text}</span>{:else}{seg.text}{/if}{/each}
{/snippet}

{#if ex}
  <div class="cur">
    <div class="var-head"><span class="var-tag">{t.tag}</span><span class="var-of">{t.instead} <span class="san">{moveLabel(ex.mistake)}</span></span></div>
    <div class="cur-head">
      {#if r}
        <h2 class="po-result" class:ok={r.reached}>{#if r.reached}<Check size={22} strokeWidth={2.4} aria-hidden="true" />{/if}{(r.reached ? t.kept : t.lost)[ex.goal]}</h2>
      {:else}
        <h2>{t.goal[ex.goal]}</h2>
      {/if}
    </div>
    {#if !r}<p class="note po-why">{t.forMoves}</p>{/if}
    <p class="po-count">{fmt(t.count, { n, total: MOVES })}</p>
    <div class="po-bar" aria-hidden="true">
      {#each { length: MOVES } as _, i (i)}<i class:done={i < done} class:now={!r && i === done}></i>{/each}
    </div>

    {#if r}
      <p class="po-goal">
        {#if r.over === "win"}{t.mates}{:else if r.draw}{r.draw === "stalemate" ? t.stalemate[playOn.moves.length % 2 ? "them" : "you"] : t.draw[r.draw]} {t.drawFor[ex.goal]}{:else if r.over === "loss"}{t.mated}
        {:else if r.reached}{fmt(t.heldFor, { n: done })}
        {:else if r.costly.length}{r.costly.length === 1 ? t.costliest : t.bitByBitWith}
          {#each r.costly as c, i (c.id)}{i === 0 ? " " : i === r.costly.length - 1 ? ` ${t.and} ` : ", "}<button class="link-btn" onclick={() => playOn.goTo(playOn.moves.indexOf(c))}>{moveLabel(c)}</button>{/each}.
        {:else}{t.bitByBit}{/if}
        {#if playOn.taken}{fmt(t.takenBack, { n: playOn.taken })}{/if}
      </p>
      {#if r.score && ex.startScore}
        <div class="cur-eval"><span class="what">{m.review.evaluation}</span><span class="v">{formatScore(ex.startScore)}</span><span class="arrow">→</span><span class="v after">{formatScore(r.score)}</span></div>
      {/if}
    {:else if playOn.phase === "error"}
      <p class="pz-feedback bad" role="alert"><X size={18} strokeWidth={2.4} aria-hidden="true" />{fmt(t.error, { error: playOn.error ?? "" })}</p>
    {:else if playOn.back}
      {@const back = playOn.back}
      <p class="pz-feedback bad" aria-live="polite"><X size={18} strokeWidth={2.4} aria-hidden="true" />{fmt(t.back, { move: moveLabel(back.move) })}</p>
      {#if back.sentences.length}
        {#snippet why()}{#each back.sentences as s, i (i)}<p class="cur-why" class:main={i === 0}>{@render sentence(s)}</p>{/each}{/snippet}
        {#if back.coach}<Coach coach={back.coach} notes={back.notes}>{@render why()}</Coach>{:else}{@render why()}{/if}
        <p class="note">{playOn.arrow ? t.arrow : playOn.hintSquare ? t.hintPiece : t.again}</p>
      {:else}
        <p class="cur-why main">{t.neutral[ex.goal]}</p>
        {#if playOn.arrow || playOn.hintSquare}<p class="note">{playOn.arrow ? t.arrow : t.hintPiece}</p>{/if}
      {/if}
    {:else}
      <p class="pz-feedback" class:wait={playOn.phase === "thinking"} aria-live="polite">{playOn.phase === "thinking" ? t.thinking : t.yours}</p>
      {#if playOn.hintSquare}<p class="note">{t.hintPiece}</p>{/if}
    {/if}

    <p class="line long steps">
      {#each playOn.moves as x, i (x.id)}
        {#if r}<button class="line-mv" aria-current={i === at} onclick={() => playOn.goTo(i)}>{labels[i]}</button>
        {:else}<span class="line-mv" aria-current={i === at}>{labels[i]}</span>{/if}
      {/each}
    </p>
  </div>
{/if}
