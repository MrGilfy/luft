<script lang="ts">
  // An opening lesson's Watch phase: the board from the lesson's
  // side, the main line from the start position move by move, one sentence per move on why it is
  // played, in the chosen coach's voice (a bubble for Burl and Mila, Mila's terms in boxes; plain
  // text without a coach). Where nothing specific is found, only the move. An arrow on the board
  // for what the sentence names. Keys: → or Enter next, ← back, Home, End, T to Try, W to
  // What if …?, Esc back. Where the lesson's move is bad after a frequent other move of theirs, a
  // note says so.
  import { onMount } from "svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Board, { type Arrow } from "./Board.svelte";
  import Coach from "./Coach.svelte";
  import Explorer from "./Explorer.svelte";
  import LessonSteps from "./LessonSteps.svelte";
  import { fmt, m } from "../lib/i18n";
  import { lessonRun, lessonVoice } from "../lib/lessonRun.svelte";
  import type { TermNote } from "../lib/coach";
  import { isMine, moveText } from "../lib/openings.svelte";
  import { settings } from "../lib/settings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";
  import { carefulAt, words as deviationWords } from "../lib/whatIf.svelte";

  const t = m.openings.lesson;

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey || e.target instanceof HTMLInputElement) return;
      const n = lessonRun.lesson?.uci.length ?? 0;
      const keys: Record<string, () => void> = {
        ArrowRight: () => lessonRun.next(),
        Enter: () => lessonRun.next(),
        ArrowLeft: () => lessonRun.back(),
        Home: () => lessonRun.goTo(0),
        End: () => lessonRun.goTo(n),
        t: () => lessonRun.toTry(),
        T: () => lessonRun.toTry(),
        w: () => lessonRun.toWhatIf(),
        W: () => lessonRun.toWhatIf(),
        Escape: () => lessonRun.close(),
      };
      const action = keys[e.key];
      if (!action || (e.key === "Enter" && e.target instanceof HTMLButtonElement)) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const side = $derived(lessonRun.side());
  const n = $derived(lessonRun.lesson?.uci.length ?? 0);
  const board = $derived(lessonRun.board());
  const now = $derived(lessonRun.current());
  const voice = $derived(lessonVoice(settings.value.review?.voice));
  const coach = $derived(voice === "standard" ? null : voice);
  const arrows = $derived<Arrow[]>(now?.text && now.idea.arrow ? [{ orig: now.idea.arrow[0], dest: now.idea.arrow[1], kind: "yellow" }] : []);
  const careful = $derived(lessonRun.lesson ? carefulAt(lessonRun.lesson, lessonRun.ply) : []);
  /** Mila's terms at this move, as the coach's boxes. */
  const notes = $derived<TermNote[]>(
    (now?.notes ?? []).map((term) => ({ term, ...m.lessons.mila.terms[term] }) as unknown as TermNote),
  );
</script>

{#snippet words()}
  <p class="cur-why main lesson-why">
    {#each now?.segments ?? [] as seg, k (k)}{#if seg.term}<span class="term" title={m.lessons.mila.terms[seg.term].note}>{seg.text}</span>{:else}{seg.text}{/if}{/each}
  </p>
{/snippet}

<section class="screen op" aria-label={m.openings.title}>
  <div class="stage">
    <div class="board-col">
      <div class="board-row no-eval">
        <Board fen={board.fen} orientation={side} turn={board.turn} lastMove={board.last} {arrows} />
      </div>
    </div>
  </div>

  <aside class="panel rv-panel op-panel" aria-label={t.panel}>
    <div class="panel-body" use:scrollEdge>
      <div class="section">
        <div class="lesson-top">
          <button class="btn sm ghost lib-back" title={t.backTitle} onclick={() => lessonRun.close()}><ChevronLeft size={16} aria-hidden="true" />{t.back}</button>
          <LessonSteps />
        </div>
        <div class="lesson-name"><h1>{lessonRun.name}</h1>{#if now}<span class="num">{fmt(t.moveOf, { k: lessonRun.ply, n })}</span>{/if}</div>
        {#if now}
          <div class="lesson-move">
            <span class="lesson-san">{moveText(lessonRun.ply - 1, now.san)}</span>
            <span class="lesson-who">{now.idea.color === side ? t.yours : t.theirs[now.idea.color]}</span>
          </div>
          {#if now.text}
            {#if coach}
              <Coach {coach} {notes}>{@render words()}</Coach>
            {:else}
              {@render words()}
            {/if}
          {/if}
          {#each careful as d (d.id)}<p class="lesson-careful"><strong>{t.whatIf.careful}</strong> {deviationWords(d.id).careful}</p>{/each}
        {:else}
          <p class="lesson-start">{t.start}</p>
        {/if}
        <div class="lib-moves lesson-moves" aria-label={m.openings.movesLabel}>
          {#each lessonRun.said as s, i (i)}
            <button class:mine={isMine(i, side)} class:ahead={i >= lessonRun.ply} aria-current={i + 1 === lessonRun.ply ? "true" : undefined} onclick={() => lessonRun.goTo(i + 1)}>{moveText(i, s.san)}</button>
          {/each}
        </div>
        <Explorer fen={board.fen} mark={lessonRun.lesson && lessonRun.ply < n ? { uci: lessonRun.lesson.uci[lessonRun.ply], label: "line" } : null} />
        {#if !now}<p class="lesson-note">{t.tryNote}</p>{/if}
      </div>
    </div>
    <footer class="rv-foot lesson-foot">
      <button class="btn" title={t.prev} disabled={lessonRun.ply === 0} onclick={() => lessonRun.back()}><ChevronLeft aria-hidden="true" /></button>
      {#if lessonRun.ply < n}
        <button class="btn primary" title={t.next} onclick={() => lessonRun.next()}>{m.welcome.next} <span class="kbd">→</span></button>
        <button class="btn lesson-skip" title={t.toTryTitle} onclick={() => lessonRun.toTry()}>{t.skip} <span class="kbd">T</span></button>
      {:else}
        <button class="btn primary" title={t.toTryTitle} onclick={() => lessonRun.toTry()}>{t.toTry} <span class="kbd">T</span></button>
      {/if}
    </footer>
  </aside>
</section>
