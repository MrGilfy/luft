<script lang="ts">
  // Review mode: a small evaluation graph for orientation, then
  // only the current move: its class, the evaluation before → after, and for mistakes the
  // better move with its line, "Show better line" and "Retry". The better line, a retry and a
  // variation the user plays replace this view until they end.
  import Badge from "./Badge.svelte";
  import Coach from "./Coach.svelte";
  import EvalGraph from "./EvalGraph.svelte";
  import { HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { formatScore } from "../lib/board/eval";
  import { fmt, m } from "../lib/i18n";
  import { evalChange, lineLabels, moveLabel, moveNumberOf, sideName } from "../lib/review-labels";
  import { keyMoments as keyMomentsOf, type Sentence } from "../lib/explain";
  import { termNote } from "../lib/coach";
  import { review, type Node } from "../lib/review.svelte";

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
  const lastMove = $derived(main.length ? moveNumberOf(main.length) : 0);
  /** The explanation of the current move of the game (inaccuracy to blunder, both players), in
   *  the chosen voice; the coach's rare word after a good move of yours, and (Mila) the terms
   *  explained at this move. */
  const said = $derived(mr && node ? review.said(node) : []);
  const coach = $derived(said.some((s) => s.coach) ? review.voiced?.coach ?? null : null);
  const quiet = $derived(review.quietWord(node));
  const notes = $derived(review.termNotes(node));
</script>

{#snippet sentence(s: Sentence, mistake: Node)}
  {#each s.segments as seg, k (k)}{#if "text" in seg && seg.term}<span class="term" title={termNote(seg.term)}>{seg.text}</span>{:else if "text" in seg}{seg.text}{:else if "better" in seg}<button class="why-mv" title={m.review.showBetterLine} onclick={() => review.showBetterLine()}>{seg.san}</button>{:else}<button class="why-mv" class:key={seg.key} title={seg.key ? m.explain.keyMove : undefined} onclick={() => s.line && review.showFactLine(mistake, s.line, seg.move)}>{seg.san}</button>{/if}{/each}
{/snippet}

<div class="cur">
  <div class="mini-graph">
    <EvalGraph {evals} {marks} current={anchor} height={44} phases={phaseStarts} onjump={(ply) => review.reviewAt(ply === 0 ? main[0] : main[ply - 1])} />
  </div>
  <div class="cur-top">
    <button class="link-btn" onclick={() => review.toSummary()}>← {m.review.summary}</button>
    {#if anchor > 0}<span class="pos">{fmt(m.review.position, { n: moveNumberOf(anchor), total: lastMove })}</span>{/if}
  </div>

  {#if review.retry}
    {@const r = review.retry}
    {@const cls = review.moveReview(r.mistake)?.class as MoveClass | undefined}
    <div class="cur-label"><span>{m.review.retryLabel}<span class="side">{fmt(m.review.retryMove, { n: moveNumberOf(r.mistake.ply) })}</span></span></div>
    <div class="cur-head">
      {#if cls}<Badge {cls} size="xl" />{/if}
      <h2>
        {fmt(m.review.retryFind, { move: r.mistake.san ?? "" })}
        {#if cls}<span class="cls-word" style:color="var(--c-{cls}-text)">{fmt(m.review.retryWas, { move: moveLabel(r.mistake), cls: m.classes[cls] })}</span>{/if}
      </h2>
    </div>
    {#if r.pending}
      <p class="note">{fmt(m.review.retryChecking, { move: moveLabel(r.tried) })}</p>
    {:else if r.error}
      <p class="note status-error">{r.error}</p>
    {:else if r.result}
      {@const tried = r.result.class as MoveClass}
      <div class="try-row">
        <Badge cls={tried} size="md" />
        <span class="verdict"><span class="san">{r.tried?.san}</span>{m.classes[tried]}</span>
        <span class="ev">{formatScore(r.result.score_white)}</span>
      </div>
      <p class="note">{fmt(r.result.accepted ? m.review.retryGood : m.review.retryNotYet, { move: moveLabel(r.tried), cls: m.classes[tried] })}</p>
      <div class="actions">
        {#if r.result.accepted}
          <button class="btn md" onclick={() => { const mistake = r.mistake; review.endRetry(); review.go(mistake); review.showBetterLine(); }}>{m.review.showBetterLine} <span class="kbd">B</span></button>
        {:else}
          <button class="btn md" onclick={() => review.retryAgain()}>{m.review.retryAgain} <span class="kbd">R</span></button>
        {/if}
        <button class="btn md ghost" onclick={() => review.endRetry()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
      </div>
    {:else}
      <p class="note">{m.review.retryHint}</p>
      <div class="actions">
        <button class="btn md" onclick={() => { const mistake = r.mistake; review.endRetry(); review.go(mistake); review.showBetterLine(); }}>{m.review.showBetterLine} <span class="kbd">B</span></button>
        <button class="btn md ghost" onclick={() => review.endRetry()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
      </div>
    {/if}
  {:else if review.factLine && review.onFactLine() && node}
    {@const fl = review.factLine}
    {@const labels = lineLabels(fl.line.from_ply - 1, fl.nodes.map((n) => n.san ?? ""))}
    {@const flMr = review.moveReview(fl.mistake)}
    {@const told = flMr ? review.said(fl.mistake).find((x) => x.line === fl.source) : undefined}
    <div class="cur-label"><span>{fl.line.from_ply === fl.mistake.ply ? m.explain.lineInstead : m.explain.lineAfter} <span class="san">{moveLabel(fl.mistake)}</span></span></div>
    <div class="cur-head"><h2>{moveLabel(node)}</h2></div>
    {#if told}<p class="cur-why main">{@render sentence(told, fl.mistake)}</p>{/if}
    <p class="line long">
      {#each fl.nodes as n, i (n.id)}
        <button class="line-mv" class:key={i === fl.line.key} aria-current={n === node} onclick={() => review.go(n)}>{labels[i]}</button>
      {/each}
    </p>
    <p class="note">{m.explain.lineHint}</p>
    <div class="actions"><button class="btn md" onclick={() => review.go(fl.mistake)}>{m.review.backToGame} <span class="kbd">Esc</span></button></div>
  {:else if variation && review.betterFor && node}
    {@const mistake = review.betterFor}
    {@const nodes = review.betterLineNodes(mistake)}
    {@const labels = lineLabels(mistake.ply - 1, nodes.map((n) => n.san ?? ""))}
    {@const lineScore = mistake.parent ? review.analysis?.lines[mistake.parent.ply]?.[0]?.score : undefined}
    <div class="cur-label"><span>{m.review.betterLineInstead} <span class="san">{moveLabel(mistake)}</span></span></div>
    <div class="cur-head">
      <Badge cls="best" size="xl" />
      <h2>
        {moveLabel(node)}
        {#if lineScore}
          {@const white = mistake.parent?.fen.split(" ")[1] === "w"}
          <span class="cls-word" style:color="var(--c-best-text)">{m.review.lineEval}<span class="num cls-ev">{formatScore({ kind: lineScore.kind, value: white ? lineScore.value : -lineScore.value })}</span></span>
        {/if}
      </h2>
    </div>
    <p class="line long">
      {#each nodes as n, i (n.id)}
        <button class="line-mv" aria-current={n === node} onclick={() => review.showBetterLine(i)}>{labels[i]}</button>
      {/each}
    </p>
    <p class="note">{m.review.betterLineHint}</p>
    <div class="actions"><button class="btn md" onclick={() => review.go(mistake)}>{m.review.backToGame} <span class="kbd">Esc</span></button></div>
  {:else if variation && node}
    <div class="cur-label"><span>{m.review.variation}</span></div>
    <div class="cur-head"><h2>{moveLabel(node)}{#if live}<span class="cls-word muted">{formatScore(live.score)}</span>{/if}</h2></div>
    <p class="note">{fmt(m.review.variationFrom, { move: moveLabel(variation) })}</p>
    <div class="actions">
      <button class="btn md" onclick={() => review.backToMainline()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
      <button class="btn md ghost" onclick={() => review.deleteVariation()}>{m.review.deleteVariation}</button>
    </div>
  {:else if mr && node}
    {@const cls = mr.class as MoveClass}
    {@const keyIndex = keyMoments.findIndex((k) => k.ply === mr.ply)}
    {@const change = evalChange(node)}
    {@const who = g?.user_color === mr.color ? m.review.you : sideName(mr.color)}
    <div class="cur-label">
      <span class="where">{fmt(m.review.moveN, { n: moveNumberOf(node.ply) })}<span class="side" title={who}>{who}</span></span>
      {#if keyIndex >= 0}<span class="key">{fmt(m.review.keyMoment, { n: keyIndex + 1, total: keyMoments.length })}</span>{/if}
    </div>
    <div class="cur-head">
      <Badge {cls} size="xl" />
      <h2>{moveLabel(node)}<span class="cls-word" style:color="var(--c-{cls}-text)">{m.classes[cls]}</span></h2>
    </div>
    {#if change}
      <div class="cur-eval"><span class="what">{m.review.evaluation}</span><span class="v">{change.before}</span><span class="arrow">→</span><span class="v after">{change.after}</span></div>
    {/if}
    {#snippet why()}
      {#each said as s, i (i)}
        <p class="cur-why" class:main={i === 0} class:unsure={s.unsure}>{#if s.unsure}<span class="label">{m.explain.positional.label}</span>{" "}{/if}{@render sentence(s, node)}</p>
      {/each}
    {/snippet}
    {#if coach}<Coach {coach} {notes}>{@render why()}</Coach>{:else}{@render why()}{/if}
    {#if PROBLEMS.includes(cls) && node.parent}
      {@const best = review.bestLine(node)}
      {@const sans = review.lineSan(node.parent, best)}
      {@const labels = lineLabels(node.parent.ply, sans)}
      {@const score = review.evalAt(node.parent)}
      {#if sans.length}
        <div class="cur-better">
          <span class="label">{m.review.betterWas}</span>
          <div class="best-move">{labels[0]}{#if score}<span class="ev">{formatScore(score)}</span>{/if}</div>
          <p class="line">
            {#each labels as t, i (i)}<button class="line-mv" class:first={i === 0} onclick={() => review.showBetterLine(i)}>{t}</button>{/each}
          </p>
        </div>
        <div class="actions">
          <button class="btn md" onclick={() => review.showBetterLine()}>{m.review.showBetterLine} <span class="kbd">B</span></button>
          <button class="btn md" onclick={() => review.startRetry()}>{m.review.retry} <span class="kbd">R</span></button>
        </div>
        <div class="legend"><span><i class="g"></i>{m.review.arrowBetter}</span><span><i class="r"></i>{fmt(m.review.arrowReply, { move: node.san ?? "" })}</span></div>
      {/if}
    {:else if (cls === "excellent" || cls === "good") && node.parent}
      {@const sans = review.lineSan(node.parent, review.bestLine(node), 1)}
      {@const score = review.evalAt(node.parent)}
      {#if sans.length}
        <div class="cur-better">
          <span class="label">{m.review.engineChoice}</span>
          <div class="best-move plain">{lineLabels(node.parent.ply, sans)[0]}{#if score}<span class="ev">{formatScore(score)}</span>{/if}</div>
        </div>
      {/if}
      {#if quiet && review.voiced}<Coach coach={review.voiced.coach} quiet><p class="cur-why">{quiet}</p></Coach>{/if}
    {:else if cls === "book"}
      <p class="note">{g?.opening_name ? fmt(m.review.bookNote, { name: g.opening_name }) : m.review.bookNoteBare}</p>
    {:else if cls === "forced"}
      <p class="note">{m.review.forcedNote}</p>
    {:else if !said.length}
      <p class="note">{mr.is_only_move ? m.review.onlyMove : m.review.firstChoice}</p>
      {#if quiet && review.voiced}<Coach coach={review.voiced.coach} quiet><p class="cur-why">{quiet}</p></Coach>{/if}
    {/if}
  {:else if node}
    <!-- Start position, or a game without analysis yet. -->
    <div class="cur-label"><span>{m.review.currentMove}</span></div>
    <div class="cur-head"><h2>{moveLabel(node)}{#if live}<span class="cls-word muted">{formatScore(live.score)}</span>{/if}</h2></div>
    <p class="note">{m.review.tryHint}</p>
  {/if}
</div>
