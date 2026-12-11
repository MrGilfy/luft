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
  import SideSquare from "./SideSquare.svelte";
  import { drill, PLAY_ON_MOVES, yourPlies } from "../lib/drill.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { MoveClass } from "../lib/board/badges";
  import { daysUntil, isMine, moveText, rowVariation, openings as op } from "../lib/openings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  const t = m.openings.drill;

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
        Escape: () => (drill.phase === "playon" || drill.phase === "thinking" ? drill.finish() : drill.stop()),
        Enter: () => {
          if (done) (drill.nextDue() !== null ? drill.next() : drill.again());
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
  const playingOn = $derived(drill.phase === "playon" || drill.phase === "thinking" || drill.extra.length > 0);
  const variation = $derived(line ? rowVariation(line, op.learned, m.openings.mainLine) : null);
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
    if (drill.phase === "ask" && drill.arrow) return t.showNext;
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
          <button class="btn sm ghost lib-back" title={t.backTitle} onclick={() => drill.stop()}><ChevronLeft size={16} aria-hidden="true" />{t.back}</button>
          <!-- The opening small over its variation, the place in the queue beside (no "·"). -->
          <div class="eg-name tr-name">
            {#if variation}<span class="over">{line.opening_name}</span><span class="t">{variation}</span>{:else}<span class="t">{line.opening_name}</span>{/if}
            {#if drill.queue.length > 1}<span class="dim num">{fmt(t.of, { i: drill.index + 1, n: drill.queue.length })}</span>{/if}
          </div>
          {#if drill.phase === "done"}
            <div class="prompt">{t.done}</div>
            <div class="prompt-sub">{doneNote}</div>
          {:else}
            {@const mover = drill.phase === "thinking" ? board.turn : side}
            <div class="prompt"><SideSquare side={mover} label={null} size="lg" />{m.puzzles.toMove[mover]}</div>
            <div class="prompt-sub">
              {playingOn ? fmt(t.playOn, { k: Math.min(drill.playOnDone() + 1, PLAY_ON_MOVES), n: PLAY_ON_MOVES }) : fmt(t.yourMove, { k: progress.current, n: progress.total })}
            </div>
          {/if}
          <div class="history tr-cards" aria-label={t.cardsLabel}>
            {#each cards as c, i (i)}<span class={c.state}>{c.label}</span>{/each}
          </div>
          {#if drill.phase !== "done" || drill.feedback.kind === "engineError"}
            <p class="pz-feedback {drill.feedback.tone ?? ''}" aria-live="polite">
              {#if drill.feedback.tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if drill.feedback.tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}
              {feedbackText}
              {#if drill.feedback.kind === "weak" && drill.feedback.cls}<Badge cls={drill.feedback.cls as MoveClass} />{/if}
            </p>
            {#if feedbackNext}<p class="pz-due">{feedbackNext}</p>{/if}
          {/if}
          {#if drill.error && drill.feedback.kind !== "engineError"}<p class="status-error" role="alert">{fmt(t.saveError, { error: drill.error })}</p>{/if}
          <p class="tr-moves">
            {#each san.slice(0, drill.ply) as s, i (i)}<span class={isMine(i, side) ? "mine" : "auto"}>{moveText(i, s)}</span>{" "}{/each}
            {#each drill.extra as x, j (j)}<span class={x.engine ? "engine" : "mine"}>{moveText(n + j, x.san)}</span>{" "}{/each}
            {#if drill.phase === "ask" || drill.phase === "wrong"}<span class="now">{Math.floor(drill.ply / 2) + 1}{drill.ply % 2 === 0 ? "." : "…"}?</span>{/if}
          </p>
        </div>
      </div>
      <footer class="rv-foot tr-foot">
        {#if drill.phase === "done"}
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
          <button class="btn" title={t.hintTitle} disabled={drill.phase === "auto"} onclick={() => drill.hint()}><Lightbulb aria-hidden="true" />{t.hint}</button>
          <button class="btn" title={t.showTitle} disabled={drill.phase === "auto"} onclick={() => drill.showMove()}>{t.show}</button>
        {/if}
      </footer>
    </aside>
  </section>
{/if}
