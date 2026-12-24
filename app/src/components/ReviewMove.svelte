<script lang="ts">
  // Review mode: a small evaluation graph for orientation, then the current move: its class, the
  // evaluation before → after, the explanation, "Show how" (S), and after a mistake or an Excellent
  // or Good move "Show best move" (B). Both play their line on the board, move by move; the line and
  // a variation the user plays replace the move's part until "Back to game", which leaves it as it
  // was. Below, in the room that is left, the moves of the whole game.
  import Badge from "./Badge.svelte";
  import Coach from "./Coach.svelte";
  import EvalGraph from "./EvalGraph.svelte";
  import { BEST_SHOWN, HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { formatScore } from "../lib/board/eval";
  import { fmt, m } from "../lib/i18n";
  import { evalChange, lineLabels, moveLabel, sideName } from "../lib/review-labels";
  import { keyMoments as keyMomentsOf, type Sentence } from "../lib/explain";
  import { termNote } from "../lib/coach";
  import { layout } from "../lib/layout.svelte";
  import { playOn } from "../lib/playOn.svelte";
  import { review } from "../lib/review.svelte";
  import { innerHeight, innerWidth } from "svelte/reactivity/window";
  import { tick } from "svelte";
  import MoveList from "./MoveList.svelte";

  const g = $derived(review.detail?.game ?? null);
  const node = $derived(review.current);
  const result = $derived(review.analysis?.review ?? null);
  const main = $derived(review.root ? review.mainline() : []);
  const mr = $derived(review.moveReview(node));
  const variation = $derived(node ? review.variationStart() : null);
  const live = $derived(review.engineOn ? review.lines[0] : undefined);
  const keyMoments = $derived(result ? keyMomentsOf(result.moves, main) : []);

  const evals = $derived(review.root ? [review.root, ...main].map((n) => review.evalAt(n)) : []);
  const marks = $derived(
    result ? result.moves.filter((x) => [...PROBLEMS, ...HIGHLIGHTS].includes(x.class as MoveClass)).map((x) => ({ ply: x.ply, cls: x.class as MoveClass })) : [],
  );
  const phaseStarts = $derived([result?.middlegame_ply, result?.endgame_ply].filter((p): p is number => p != null && p > 0));
  const anchor = $derived(node ? review.anchorPly() : 0);
  /** In a small window the graph makes room where a long explanation leaves too few moves. */
  let cur = $state<HTMLElement>();
  let tight = $state(false);
  $effect(() => {
    void [node, coach, said, layout.rail, innerHeight.current, innerWidth.current];
    tight = false;
    void tick().then(() => {
      const body = cur?.parentElement;
      if (layout.rail && body && body.scrollHeight > body.clientHeight) tight = true;
    });
  });
  const keyIndex = $derived(keyMoments.findIndex((k) => k.ply === anchor));
  /** The explanation of the current move of the game in the chosen voice: the facts, or a
   *  coach's line after a quiet move of yours; and (Mila) the terms explained at this move. */
  const said = $derived(mr && node ? review.said(node) : []);
  const coach = $derived(said.some((s) => s.coach) ? review.voiced?.coach ?? null : null);
  const notes = $derived(review.termNotes(node));
  /** What the line on the board is, in a few words before the move it belongs to. */
  const lineOf = $derived.by(() => {
    const l = review.line;
    if (!l) return "";
    if (l.start === l.move) return m.review.lineAfter;
    return l.nodes[0].uci === l.move.uci ? m.review.lineWith : m.review.lineInstead;
  });
  /** Whether "Show how" has a line to show. */
  const how = $derived(said.some((s) => s.line));
</script>

{#snippet sentence(s: Sentence)}
  {#each s.segments as seg, k (k)}{#if seg.term}<span class="term" title={termNote(seg.term)}>{seg.text}</span>{:else}{seg.text}{/if}{/each}
{/snippet}

{#snippet graph()}
  <EvalGraph {evals} {marks} current={anchor} height={layout.rail ? 30 : 44} phases={phaseStarts} onjump={(ply) => review.reviewAt(ply === 0 ? main[0] : main[ply - 1])} />
{/snippet}

<div class="cur" class:tight bind:this={cur}>
  {#if !tight}<div class="mini-graph">{@render graph()}</div>{/if}
  <div class="cur-top">
    <button class="link-btn quiet" onclick={() => review.toSummary()}>← {m.review.summary}</button>
    {#if keyIndex >= 0}<span class="pos">{fmt(m.review.keyMoment, { n: keyIndex + 1, total: keyMoments.length })}</span>{/if}
  </div>

  {#if review.line && node}
    {@const line = review.line}
    {@const labels = lineLabels(line.start.ply, line.nodes.map((n) => n.san ?? ""))}
    {@const at = review.lineIndex()}
    {@const score = review.lineScore()}
    {@const told = line.source ? review.said(line.move).find((x) => x.line === line.source) : undefined}
    {@const goal = playOn.offered()}
    <div class="var-head"><span class="var-tag">{m.review.variation}</span><span class="var-of">{lineOf} <span class="san">{moveLabel(line.move)}</span></span></div>
    <div class="cur-head">
      <h2>
        {at < 0 ? m.review.lineStart : moveLabel(node)}
        {#if at === 0 && line.kind === "best"}<span class="cls-word"><span class="best">{m.review.bestMove}</span></span>{/if}
      </h2>
      {#if score}<span class="cur-ev"><span class="v after">{formatScore(score)}</span></span>{/if}
    </div>
    {#if told}<p class="cur-why main">{@render sentence(told)}</p>{/if}
    <p class="line long steps" title={line.key === null ? m.review.lineHint : m.review.lineHintKey}>
      {#each line.nodes as n, i (n.id)}
        <button class="line-mv" class:key={i === line.key} aria-current={i === at} onclick={() => review.step(i)}>{labels[i]}</button>
      {/each}
    </p>
    <div class="actions">
      {#if review.askBest()}
        <button class="btn md primary" title={m.review.showBestTitle} onclick={() => review.showBest()}>{m.review.showBest} <span class="kbd">B</span></button>
      {:else if goal}
        <button class="btn md" title={m.review.playOn.goalNote[goal]} onclick={() => playOn.start()}>{m.review.playOn.start} <span class="kbd">P</span></button>
      {/if}
      <button class="btn md" onclick={() => review.backToGame()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
    </div>
  {:else if variation && node}
    <div class="var-head"><span class="var-tag">{m.review.variation}</span><span class="var-of" title={fmt(m.review.variationFrom, { move: moveLabel(variation) })}>{fmt(m.review.variationShort, { move: moveLabel(variation) })}</span></div>
    <div class="cur-head"><h2>{moveLabel(node)}</h2>{#if live}<span class="cur-ev"><span class="v after">{formatScore(live.score)}</span></span>{/if}</div>
    <div class="actions">
      <button class="btn md primary" onclick={() => review.backToGame()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
      <button class="btn md" onclick={() => review.deleteVariation()}>{m.review.deleteVariation}</button>
    </div>
  {:else if mr && node}
    {@const cls = mr.class as MoveClass}
    {@const change = evalChange(node)}
    {@const problem = PROBLEMS.includes(cls)}
    {@const best = BEST_SHOWN.includes(cls) && !!node.parent && review.hasBest(node)}
    <div class="cur-head">
      <Badge {cls} size="xl" />
      <h2>{moveLabel(node)}<span class="cls-word" style:color="var(--c-{cls}-text)">{m.classes[cls]}{#if g?.user_color !== mr.color}<span class="who">{g?.user_color ? g[mr.color].name : sideName(mr.color)}</span>{/if}</span></h2>
      {#if change}<span class="cur-ev" title={m.review.evaluation}><span class="v">{change.before}</span><span class="arrow">→</span><span class="v after">{change.after}</span></span>{/if}
    </div>
    {#snippet why()}
      {#each said as s, i (i)}
        <p class="cur-why" class:main={i === 0} class:unsure={s.unsure}>{#if s.unsure}<span class="label">{m.explain.positional.label}</span>{" "}{/if}{@render sentence(s)}</p>
      {/each}
    {/snippet}
    {#if said.length}{#if coach}<Coach {coach} {notes}>{@render why()}</Coach>{:else}{@render why()}{/if}
    {:else}{#each review.plain(node) as s, i (i)}<p class="cur-why" class:main={i === 0}>{@render sentence(s)}</p>{/each}{/if}
    {#if best && review.bestAtOnce}
      {@const score = review.evalAt(node.parent)}
      <p class="best-now"><span class="what">{m.review.bestMove}</span> <b>{lineLabels(node.parent!.ply, review.lineSan(node.parent!, review.bestLine(node), 1))[0]}</b>{#if score}<span class="ev num">{formatScore(score)}</span>{/if}</p>
    {/if}
    {#if best || how}
      <div class="actions">
        {#if best}<button class="btn md" class:primary={review.askBest()} title={m.review.showBestTitle} onclick={() => review.showBest()}>{review.bestAtOnce ? m.review.showBestLine : m.review.showBest} <span class="kbd">B</span></button>{/if}
        {#if how}<button class="btn md" title={m.explain.showHowTitle} onclick={() => review.showHow()}>{m.explain.showHow} <span class="kbd">S</span></button>{/if}
      </div>
    {/if}
    {#if best && problem}
      <!-- What the arrow shows is said beside the mouse on it; here for a screen reader. -->
      <p class="visually-hidden">{fmt(m.review.arrowReply, { move: node.san ?? "" })}</p>
    {:else if cls === "book" && g?.opening_name}
      <p class="note">{fmt(m.review.bookNote, { name: g.opening_name })}</p>
    {/if}
  {:else if node}
    <!-- Start position, or a game without analysis yet. -->
    <div class="cur-head"><h2>{moveLabel(node)}</h2>{#if live}<span class="cur-ev"><span class="v after">{formatScore(live.score)}</span></span>{/if}</div>
    <p class="note">{m.review.tryHint}</p>
  {/if}
</div>
<MoveList />
