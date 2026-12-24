<script lang="ts">
  // The drill: the board from your side, the panel
  // with the prompt, one card per move of yours, the feedback and the moves so far. The other
  // side's moves come from the line; Stockfish plays only when playing on, here and never next
  // to the Play view (rule 1).
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Lightbulb from "@lucide/svelte/icons/lightbulb";
  import X from "@lucide/svelte/icons/x";
  import Badge from "./Badge.svelte";
  import Board, { type Arrow, type SquareMark } from "./Board.svelte";
  import Explorer from "./Explorer.svelte";
  import LessonSteps from "./LessonSteps.svelte";
  import WhatIfList from "./WhatIfList.svelte";
  import { drill, PLAY_ON_MOVES, yourPlies } from "../lib/drill.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { MoveClass } from "../lib/board/badges";
  import { daysUntil, isMine, moveText, positionAt, rowVariation, openings as op } from "../lib/openings.svelte";
  import { lessonRun, lessonVoice } from "../lib/lessonRun.svelte";
  import { settings } from "../lib/settings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  const t = m.openings.drill;
  const tl = m.openings.lesson;
  /** A lesson's Try phase: practice, and the lesson's end instead of the drill's. */
  const lesson = $derived(drill.practice !== null);
  const inList = $derived(lesson ? lessonRun.inList() : undefined);
  let adding = $state(false);
  /** Added from this lesson's end (else it was on the list before). */
  let added = $state(false);

  async function addToList() {
    adding = true;
    await op.learn();
    adding = false;
    added = true;
  }

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement) return;
      const done = drill.phase === "done";
      const keys: Record<string, () => void> = {
        h: () => drill.hint(),
        H: () => drill.hint(),
        s: () => drill.showMove(),
        S: () => drill.showMove(),
        w: () => drill.practice && lessonRun.toWhatIf(),
        W: () => drill.practice && lessonRun.toWhatIf(),
        Escape: () => (drill.practice ? lessonRun.close() : drill.phase === "playon" || drill.phase === "thinking" ? drill.finish() : drill.stop()),
        Enter: () => {
          if (done && drill.practice) (lessonRun.hasWhatIf() ? lessonRun.toWhatIf() : lessonRun.again());
          else if (done) (drill.nextDue() !== null ? drill.next() : drill.again());
        },
      };
      const action = keys[e.key];
      if (!action) return;
      if (e.key === "Enter" && e.target instanceof HTMLButtonElement) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const line = $derived(drill.line());
  const side = $derived(drill.side());
  const board = $derived(drill.board());
  const san = $derived(drill.lineSan());
  const progress = $derived(drill.progress());
  const n = $derived(line?.moves.length ?? 0);
  // A lesson's Try: how players answered your last move (the line's answer marked), never the
  // move you are asked for; before your first move only a short line.
  const tryExplorer = $derived.by(() => {
    if (!lesson || !line || drill.phase === "done") return null;
    let mine = drill.ply - 1;
    while (mine >= 0 && !isMine(mine, side)) mine--;
    if (mine < 0) return { fen: null, mark: null, answersTo: null };
    return { fen: positionAt(line.moves, mine + 1).fen, mark: line.moves[mine + 1] ?? null, answersTo: moveText(mine, san[mine]) };
  });
  const playingOn = $derived(drill.phase === "playon" || drill.phase === "thinking" || drill.extra.length > 0);
  const variation = $derived(line && !drill.practice ? rowVariation(line, op.learned, m.openings.mainLine) : null);
  const dueLeft = $derived(drill.phase === "done" ? (drill.nextDue() === null ? 0 : drill.queue.filter((l, i) => i !== drill.index && l.due_at !== null && l.due_at <= Date.now()).length) : 0);

  const arrows = $derived<Arrow[]>(drill.arrow ? [{ orig: drill.arrow[0], dest: drill.arrow[1], kind: "better" }] : []);
  const marks = $derived<SquareMark[]>(drill.hintSquare ? [{ square: drill.hintSquare, kind: "target", tone: "won" }] : []);

  /** The cards: your moves in the line. */
  const cards = $derived(
    yourPlies(n, side).map((i) => {
      const state = drill.cards[i] ?? "pending";
      const no = Math.floor(i / 2) + 1;
      const dots = i % 2 === 0 ? "." : "…";
      const label = i < drill.ply ? `${no}${dots}${san[i]}` : i === drill.ply && drill.phase !== "done" ? `${no}${dots}?` : `${no}${dots}`;
      return { state, label };
    }),
  );

  function whenText(at: number | null): string {
    if (at === null) return "";
    const d = daysUntil(at, Date.now());
    return d <= 1 ? t.tomorrow : fmt(t.whenDays, { n: d });
  }

  const doneNote = $derived.by(() => {
    const r = drill.result;
    if (!r) return "";
    if (r !== "solved") return t.result[r];
    const when = whenText(drill.after?.due_at ?? null);
    return drill.wasDue ? fmt(t.clean, { when }) : fmt(t.cleanPractice, { when });
  });

  const feedbackText = $derived.by(() => {
    const f = drill.feedback;
    switch (f.kind) {
      case "fine":
        return playingOn && f.cls ? fmt(t.fine, { san: f.san ?? "" }) : fmt(t.right, { san: f.san ?? "" });
      case "wrong":
        return fmt(t.wrong, { san: f.san ?? "" });
      case "remember":
        return tl.rememberTitle[lessonVoice(settings.value.review?.voice)];
      case "weak":
        return fmt(t.weak, { san: f.san ?? "", cls: f.cls ? m.classes[f.cls as MoveClass] : "" });
      case "thinking":
        return t.thinking;
      case "engineError":
        return fmt(t.engineError, { error: drill.error ?? "" });
      default:
        return "";
    }
  });
  const feedbackNext = $derived.by(() => {
    const f = drill.feedback;
    if (drill.phase === "wrong" && f.kind === "wrong") return fmt(t.wrongNext, { better: f.better ?? "" });
    // The reason below the heading, in the text's color; gone once the move is shown.
    if (f.kind === "remember" && !drill.arrow) return fmt(tl.remember[lessonVoice(settings.value.review?.voice)], { text: (f.text ?? "").replace(/^./, (c) => c.toLowerCase()) });
    if (drill.arrow && (drill.phase === "ask" || f.kind === "remember")) return t.showNext;
    if (drill.phase !== "done" && drill.hintSquare) return t.hintPiece;
    if (drill.phase === "playon" && f.kind === "weak" && f.better) return fmt(t.weakNext, { better: f.better });
    return "";
  });
</script>

{#if line}
  <section class="screen op" aria-label={m.openings.title}>
    <div class="stage">
      <div class="board-col">
        <div class="board-row no-eval">
          <Board
            fen={board.fen}
            orientation={side}
            turn={board.turn}
            lastMove={board.last}
            check={board.check}
            dests={drill.dests()}
            {arrows}
            {marks}
            onmove={(orig, dest, promotion) => drill.play(orig, dest, promotion)}
          />
        </div>
      </div>
    </div>

    <aside class="panel rv-panel op-panel" aria-label={t.panel}>
      <div class="panel-body" use:scrollEdge>
        <div class="section">
          {#if lesson}
            <div class="lesson-top">
              <button class="btn sm ghost lib-back" title={tl.backTitle} onclick={() => lessonRun.close()}><ChevronLeft size={16} aria-hidden="true" />{tl.back}</button>
              <LessonSteps />
            </div>
          {:else}
            <button class="btn sm ghost lib-back" title={t.backTitle} onclick={() => drill.stop()}><ChevronLeft size={16} aria-hidden="true" />{t.back}</button>
          {/if}
          <!-- The opening small over its variation, the place in the queue beside (no "·"). -->
          <div class="eg-name tr-name">
            {#if variation}<span class="over">{line.opening_name}</span><span class="t">{variation}</span>{:else}<span class="t">{line.opening_name}</span>{/if}
            {#if drill.queue.length > 1}<span class="dim num">{fmt(t.of, { i: drill.index + 1, n: drill.queue.length })}</span>{/if}
          </div>
          {#if drill.phase === "done" && lesson}
            {@const help = Object.values(drill.cards).filter((c) => c !== "solved").length}
            <div class="prompt">{tl.done}</div>
            <div class="prompt-sub">{help ? fmt(tl.doneHelped, { n: help }) : fmt(tl.doneClean, { n: Object.keys(drill.cards).length })}</div>
            {#if inList}
              <p class="lesson-ask">{fmt(added ? tl.added : tl.alreadyInList, { name: lessonRun.name })}</p>
            {:else}
              <p class="lesson-ask"><strong>{fmt(tl.askList, { name: lessonRun.name })}</strong> {tl.askListNote}</p>
            {/if}
          {:else if drill.phase === "done"}
            <div class="prompt">{t.done}</div>
            <div class="prompt-sub">{doneNote}</div>
          {:else}
            {@const mover = drill.phase === "thinking" ? board.turn : side}
            <div class="prompt">{m.puzzles.toMove[mover]}</div>
            <div class="prompt-sub">
              {playingOn ? fmt(t.playOn, { k: Math.min(drill.playOnDone() + 1, PLAY_ON_MOVES), n: PLAY_ON_MOVES }) : fmt(t.yourMove, { k: progress.current, n: progress.total })}
            </div>
          {/if}
          <div class="history tr-cards" aria-label={t.cardsLabel}>
            {#each cards as c, i (i)}<span class={c.state}>{c.label}</span>{/each}
          </div>
          {#if (drill.phase !== "done" && !(drill.feedback.kind === "remember" && drill.arrow)) || drill.feedback.kind === "engineError"}
            <p class="pz-feedback {drill.feedback.tone ?? ''}" aria-live="polite">
              {#if drill.feedback.tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if drill.feedback.tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}
              {feedbackText}
              {#if drill.feedback.kind === "weak" && drill.feedback.cls}<Badge cls={drill.feedback.cls as MoveClass} />{/if}
            </p>
          {/if}
          {#if feedbackNext}<p class="pz-due">{feedbackNext}</p>{/if}
          {#if drill.error && drill.feedback.kind !== "engineError"}<p class="status-error" role="alert">{fmt(t.saveError, { error: drill.error })}</p>
          {/if}
          {#if drill.phase !== "done"}
          <p class="tr-moves">
            {#each san.slice(0, drill.ply) as s, i (i)}<span class={isMine(i, side) ? "mine" : "auto"}>{moveText(i, s)}</span>{" "}{/each}
            {#each drill.extra as x, j (j)}<span class={x.engine ? "engine" : "mine"}>{moveText(n + j, x.san)}</span>{" "}{/each}
          </p>
          {/if}
          {#if drill.phase === "done" && lessonRun.hasWhatIf() && lesson}
            <h2 class="lesson-h">{tl.whatIf.title}</h2>
            <WhatIfList />
          {/if}
          {#if tryExplorer}
            <Explorer fen={tryExplorer.fen} mark={tryExplorer.mark ? { uci: tryExplorer.mark, label: "line" } : null} answersTo={tryExplorer.answersTo} />
          {/if}
        </div>
      </div>
      <footer class="rv-foot tr-foot">
        {#if drill.phase === "done" && lesson && lessonRun.hasWhatIf()}
          {#if inList}
            <button class="btn" onclick={() => lessonRun.again()}>{tl.again}</button>
          {:else}
            <button class="btn" disabled={adding} onclick={() => void addToList()}>{tl.addToList}</button>
          {/if}
          <button class="btn primary tr-next" title={tl.whatIf.startTitle} onclick={() => lessonRun.toWhatIf()}>{tl.whatIf.start}</button>
        {:else if drill.phase === "done" && lesson}
          {#if inList}
            <button class="btn" onclick={() => lessonRun.again()}>{tl.again}</button>
            <button class="btn primary tr-next" onclick={() => lessonRun.close()}>{tl.toOpening}</button>
          {:else}
            <button class="btn" onclick={() => lessonRun.close()}>{tl.notNow}</button>
            <button class="btn primary tr-next" disabled={adding} onclick={() => void addToList()}>{tl.addToList}</button>
          {/if}
        {:else if drill.phase === "done"}
          <button class="btn" onclick={() => drill.again()}>{t.again}</button>
          {#if drill.nextDue() !== null}
            <button class="btn primary tr-next" onclick={() => drill.next()}>{t.next}<span class="due num">{fmt(t.nextDue, { n: dueLeft })}</span></button>
          {:else}
            <button class="btn primary tr-next" onclick={() => drill.stop()}>{t.toList}</button>
          {/if}
        {:else if playingOn}
          <button class="btn" title={t.engineHintTitle} disabled={drill.phase !== "playon"} onclick={() => drill.hint()}><Lightbulb aria-hidden="true" />{t.hint}</button>
          <button class="btn" title={t.stopTitle} onclick={() => drill.finish()}>{t.stop}</button>
        {:else}
          <button class="btn" title={t.hintTitle} disabled={drill.phase === "auto"} onclick={() => drill.hint()}><Lightbulb aria-hidden="true" />{t.hint} <span class="kbd">H</span></button>
          <button class="btn" title={t.showTitle} disabled={drill.phase === "auto"} onclick={() => drill.showMove()}>{t.show} <span class="kbd">S</span></button>
        {/if}
      </footer>
    </aside>
  </section>
{/if}
