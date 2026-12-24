<script lang="ts">
  // "What if …?" of an opening lesson: the opponent's most frequent other moves as a list; one of
  // them on the board, your answer, then the explanation in the chosen coach's voice and how it
  // may go on. Keys: Enter next, H hint, S show, ← → through the moves after the answer, Esc to
  // the list, then back to the opening.
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Lightbulb from "@lucide/svelte/icons/lightbulb";
  import X from "@lucide/svelte/icons/x";
  import Board, { type Arrow, type SquareMark } from "./Board.svelte";
  import Coach from "./Coach.svelte";
  import LessonSteps from "./LessonSteps.svelte";
  import WhatIfList from "./WhatIfList.svelte";
  import { fmt, m } from "../lib/i18n";
  import { lessonRun, lessonVoice } from "../lib/lessonRun.svelte";
  import { isMine, moveText, numbered, sansOf } from "../lib/openings.svelte";
  import { settings } from "../lib/settings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";
  import { lineOf, whatIf, words } from "../lib/whatIf.svelte";

  const tl = m.openings.lesson;
  const t = tl.whatIf;

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey || e.target instanceof HTMLInputElement) return;
      const list = whatIf.phase === "list";
      const keys: Record<string, () => void> = {
        Enter: () => {
          if (list && whatIf.nextOpen() === null) lessonRun.close();
          else if (list || whatIf.phase === "answered") whatIf.next();
        },
        h: () => whatIf.hint(),
        H: () => whatIf.hint(),
        s: () => whatIf.show(),
        S: () => whatIf.show(),
        ArrowLeft: () => whatIf.goTo(whatIf.ply - 1),
        ArrowRight: () => whatIf.goTo(whatIf.ply + 1),
        Escape: () => (list ? lessonRun.close() : whatIf.toList()),
      };
      const action = keys[e.key];
      if (!action || (e.key === "Enter" && e.target instanceof HTMLButtonElement)) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const side = $derived(whatIf.side());
  const other = $derived(side === "white" ? "black" : "white");
  const board = $derived(whatIf.board());
  const d = $derived(whatIf.entry());
  const line = $derived(d ? lineOf(d) : []);
  const san = $derived(sansOf(line));
  const at = $derived(d?.before.length ?? 0);
  /** The lesson's move they did not play. */
  const instead = $derived(d && whatIf.lesson ? numbered(at, sansOf(whatIf.lesson.uci)[at]) : "");
  const voice = $derived(lessonVoice(settings.value.review?.voice));
  const coach = $derived(voice === "standard" ? null : voice);
  const arrows = $derived<Arrow[]>(whatIf.arrow ? [{ orig: whatIf.arrow[0], dest: whatIf.arrow[1], kind: "better" }] : []);
  const marks = $derived<SquareMark[]>(whatIf.hintSquare ? [{ square: whatIf.hintSquare, kind: "target", tone: "won" }] : []);
  const v = $derived(whatIf.verdict);
  const tone = $derived(!v ? "" : ["right", "alsoRight", "shown"].includes(v.kind) ? "ok" : v.kind === "playable" ? "" : "bad");
  const said = $derived(whatIf.said());
  const below = $derived(whatIf.phase === "ask" ? (whatIf.arrow ? m.openings.drill.showNext : whatIf.hintSquare ? m.openings.drill.hintPiece : "") : "");
</script>

{#snippet why(text: string)}<p class="cur-why main lesson-why">{text}</p>{/snippet}

<section class="screen op" aria-label={m.openings.title}>
  <div class="stage">
    <div class="board-col">
      <div class="board-row no-eval">
        <Board fen={board.fen} orientation={side} turn={board.turn} lastMove={board.last} check={board.check} dests={whatIf.dests()} {arrows} {marks} onmove={(o, x, p) => whatIf.play(o, x, p)} />
      </div>
    </div>
  </div>

  <aside class="panel rv-panel op-panel" aria-label={tl.panel}>
    <div class="panel-body" use:scrollEdge>
      <div class="section">
        <div class="lesson-top">
          <button class="btn sm ghost lib-back" title={tl.backTitle} onclick={() => lessonRun.close()}><ChevronLeft size={16} aria-hidden="true" />{tl.back}</button>
          <LessonSteps />
        </div>
        {#if !d}
          <h1 class="lib-title">{t.title}</h1>
          <p class="lesson-start">{whatIf.nextOpen() === null ? fmt(t.done, { n: whatIf.entries().length }) : t.intro}</p>
          <WhatIfList />
        {:else}
          <div class="lesson-name"><h1>{lessonRun.name}</h1><span class="num">{fmt(t.count, { k: whatIf.index + 1, n: whatIf.entries().length })}</span></div>
          <div class="lesson-move">
            <span class="lesson-san">{numbered(at, san[at])}</span>
            <span class="lesson-who">{fmt(t.their[other], { san: instead })}</span>
          </div>
          {#if v}
            <p class="pz-feedback {tone}" aria-live="polite">
              {#if tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}{said}
            </p>
          {:else if whatIf.phase === "ask"}
            <p class="lesson-task" aria-live="polite">{t.ask}</p>
          {/if}
          {#if below}<p class="pz-due">{below}</p>{/if}
          {#if whatIf.phase === "answered"}
            {@const w = words(d.id)}
            {#if coach}<Coach {coach}>{@render why(w[voice])}</Coach>{:else}{@render why(w[voice])}{/if}
            {#if w.also}<p class="lesson-careful">{w.also}</p>{/if}
            <p class="lesson-more">{t.more}</p>
            <div class="lib-moves" aria-label={t.more}>
              {#each san.slice(at) as s, j (j)}
                {@const i = at + j}
                <button class:mine={isMine(i, side)} class:ahead={i >= whatIf.ply} aria-current={i + 1 === whatIf.ply ? "true" : undefined} onclick={() => whatIf.goTo(i + 1)}>{moveText(i, s)}</button>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
    </div>
    <footer class="rv-foot tr-foot">
      {#if !d}
        {#if whatIf.nextOpen() === null}
          <button class="btn" onclick={() => lessonRun.again()}>{tl.again}</button>
          <button class="btn primary tr-next" onclick={() => lessonRun.close()}>{tl.toOpening}</button>
        {:else}
          <button class="btn primary tr-next" title={t.nextTitle} onclick={() => whatIf.next()}>{whatIf.done.length ? t.nextOne : m.puzzles.runs.start} <span class="kbd">Enter</span></button>
        {/if}
      {:else if whatIf.phase === "answered"}
        <button class="btn" title={m.openings.prev} aria-label={m.openings.prev} disabled={whatIf.ply <= at} onclick={() => whatIf.goTo(whatIf.ply - 1)}><ChevronLeft aria-hidden="true" /></button>
        <button class="btn" title={m.openings.next} aria-label={m.openings.next} disabled={whatIf.ply >= line.length} onclick={() => whatIf.goTo(whatIf.ply + 1)}><ChevronRight aria-hidden="true" /></button>
        <button class="btn primary tr-next" title={t.nextTitle} onclick={() => whatIf.next()}>{whatIf.nextOpen() === null ? t.toList : t.nextOne} <span class="kbd">Enter</span></button>
      {:else}
        <button class="btn" title={m.openings.drill.hintTitle} disabled={whatIf.phase === "auto"} onclick={() => whatIf.hint()}><Lightbulb aria-hidden="true" />{m.openings.drill.hint} <span class="kbd">H</span></button>
        <button class="btn" title={m.openings.drill.showTitle} disabled={whatIf.phase === "auto"} onclick={() => whatIf.show()}>{m.openings.drill.show} <span class="kbd">S</span></button>
      {/if}
    </footer>
  </aside>
</section>
