<script lang="ts">
  // Summary of an analyzed game (the Overview tab): evaluation graph with the
  // accuracy per phase under it, accuracy of both players at the head of one table of every
  // move class, and the key moments. A click on the graph, a class row or a key moment starts
  // the review there. While the game is being analyzed, the graph fills in.
  import Badge from "./Badge.svelte";
  import Coach from "./Coach.svelte";
  import EvalGraph from "./EvalGraph.svelte";
  import SidePawn from "./SidePawn.svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { engine } from "../lib/engine.svelte";
  import EngineMissing from "./EngineMissing.svelte";
  import { CLASSES, HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { fmt, m } from "../lib/i18n";
  import type { PlayerReview, Side } from "../lib/ipc";
  import { evalChange, plyLabel, sideName } from "../lib/review-labels";
  import { review } from "../lib/review.svelte";
  import { scrollEdge } from "../lib/scrollEdge";
  import { keyMoments as keyMomentsOf, summary } from "../lib/explain";

  const sides: Side[] = ["white", "black"];
  const g = $derived(review.detail?.game ?? null);
  const result = $derived(review.analysis?.review ?? null);
  const main = $derived(review.root ? review.mainline() : []);
  const evals = $derived(review.root ? [review.root, ...main].map((n) => review.evalAt(n)) : []);
  const marks = $derived(
    result ? result.moves.filter((x) => [...PROBLEMS, ...HIGHLIGHTS].includes(x.class as MoveClass)).map((x) => ({ ply: x.ply, cls: x.class as MoveClass })) : [],
  );
  const phaseStarts = $derived([result?.middlegame_ply, result?.endgame_ply].filter((p): p is number => p != null && p > 0));
  const counts = $derived.by(() => {
    const c: Record<Side, Partial<Record<MoveClass, number>>> = { white: {}, black: {} };
    for (const x of result?.moves ?? []) c[x.color][x.class as MoveClass] = (c[x.color][x.class as MoveClass] ?? 0) + 1;
    return c;
  });
  // Forced moves are listed only when they occur.
  const rows = $derived(CLASSES.filter((c) => c !== "forced" || counts.white.forced || counts.black.forced));
  // A plain recapture is not a key moment, even when it is the only good move (Great).
  const keyMoments = $derived(result ? keyMomentsOf(result.moves, main) : []);
  const players = $derived(Object.fromEntries((result?.players ?? []).map((p) => [p.color, p])) as Record<Side, PlayerReview | undefined>);

  // Phases under the graph: three equal columns, so a short phase never cuts off its values.
  // A phase the game never reached shows "–" and stays faint.
  const phases = $derived.by(() => {
    if (!result) return [];
    return (["opening", "middlegame", "endgame"] as const).map((key) => ({
      key,
      reached: key === "opening" || (key === "middlegame" ? result.middlegame_ply != null : result.endgame_ply != null),
    }));
  });
  const phaseAcc = (p: PlayerReview | undefined, key: "opening" | "middlegame" | "endgame") =>
    p ? (key === "opening" ? p.accuracy_opening : key === "middlegame" ? p.accuracy_middlegame : p.accuracy_endgame) : null;
  const pct = (v: number | null | undefined) => (v == null ? "–" : v.toFixed(1));

  /** The first move of a class, the user's first. */
  function firstOf(cls: MoveClass) {
    const moves = result?.moves ?? [];
    const user = g?.user_color;
    const hit = moves.find((x) => x.class === cls && (!user || x.color === user)) ?? moves.find((x) => x.class === cls);
    if (hit) review.reviewAt(main[hit.ply - 1]);
  }

  const running = $derived(analysis.status.game_id === g?.id && ["running", "paused"].includes(analysis.status.state) ? analysis.status : null);
  const status = $derived(review.analysis?.status ?? null);
  /** The coach's closing line, when a coach is the voice. */
  const closing = $derived(review.closing());
</script>

{#if result}
  <!-- Graph, table and closing line scroll if the panel is too short; the key moments line stays
       below them, right above the foot, so it is always in sight. -->
  <div class="ov-scroll" use:scrollEdge>
  <div class="ov-graph">
    <EvalGraph {evals} {marks} current={-1} height={48} phases={phaseStarts} onjump={(ply) => review.reviewAt(main[Math.max(0, ply - 1)])} />
    <div class="phase-strip">
      {#each phases as p (p.key)}
        <span
          class:unreached={!p.reached}
          aria-label={fmt(m.review.phaseAccuracy, {
            phase: m.review.phaseNames[p.key],
            white: sideName("white"),
            w: pct(phaseAcc(players.white, p.key)),
            black: sideName("black"),
            b: pct(phaseAcc(players.black, p.key)),
          })}
        >
          <span class="ph-name">{m.review.phaseNames[p.key]}</span>
          {#each sides as s (s)}<span class="ph-acc"><SidePawn side={s} label={null} size="sm" />{pct(phaseAcc(players[s], p.key))}</span>{/each}
        </span>
      {/each}
    </div>
  </div>

  <div class="ov-table">
    <table class="compare" aria-label={m.review.classTable}>
      <colgroup><col /><col class="c-side" /><col class="c-side" /></colgroup>
      <thead>
        <tr>
          <th></th>
          {#each sides as s (s)}
            <th><span class="who" class:you={g?.user_color === s} title={sideName(s)}><SidePawn side={s} label={null} />{sideName(s)}</span></th>
          {/each}
        </tr>
      </thead>
      <tbody>
        <tr class="acc">
          <td>{m.review.accuracy}</td>
          {#each sides as s (s)}<td><span class="acc-big">{pct(players[s]?.accuracy)}<small>%</small></span></td>{/each}
        </tr>
        <tr class="gap"><td colspan="3"></td></tr>
        {#each rows as c (c)}
          {@const w = counts.white[c] ?? 0}
          {@const b = counts.black[c] ?? 0}
          <!-- Mouse shortcut only; the keyboard reaches every move with ← / → and N. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <tr class:zero-row={w + b === 0} class:problem-first={c === "inaccuracy"} class:clickable={w + b > 0} onclick={() => w + b > 0 && firstOf(c)}>
            <td><span class="cls"><Badge cls={c} />{m.classes[c]}</span></td>
            <td class="n" class:zero={!w}>{w}</td>
            <td class="n" class:zero={!b}>{b}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if closing}
    <div class="ov-closing"><Coach coach={closing.coach}><p class="closing-line">{closing.text}</p></Coach></div>
  {/if}
  </div>

  {#if keyMoments.length}
  <!-- Closed by default, so the overview fits without scrolling (review before the release). -->
  <details class="disclosure ov-moments">
    <summary>{fmt(m.review.keyMomentsCount, { n: keyMoments.length })}<span class="meta">{m.review.keyMomentsMeta}</span></summary>
    <div class="disclosure-body" use:scrollEdge>
    {#each keyMoments as k (k.ply)}
      {@const node = main[k.ply - 1]}
      {@const change = node ? evalChange(node) : null}
      {@const said = summary(review.facts(node), k.color, k.class)}
      <button class="moment" onclick={() => review.reviewAt(node)}>
        <Badge cls={k.class as MoveClass} />
        <span class="m-san">{node?.san ? plyLabel(k.ply, node.san) : ""}</span>
        <span class="m-what">{#if g?.user_color && k.color !== g.user_color}<span class="them">{g[k.color].name}</span>{/if}{m.classes[k.class as MoveClass]}{#if said}<span class="m-sum">{said}</span>{/if}</span>
        <span class="m-delta">{change ? `${change.before} → ${change.after}` : ""}</span>
        <span class="go" aria-hidden="true">›</span>
      </button>
    {/each}
    </div>
  </details>
  {:else}
  <div class="ov-moments">
    <div class="section-head"><span class="label">{m.review.keyMoments}</span></div>
    <p class="none">{m.review.noKeyMoments}</p>
  </div>
  {/if}
{:else}
  <div class="ov-pending">
    {#if engine.missing && !running}
      <!-- Nothing will come without an engine: no promise, no empty graph. -->
      <EngineMissing lead={m.engine.missing.review} />
    {:else if status === "outdated" && !running}
      <h3>{m.review.outdatedTitle}</h3>
      <p>{m.review.outdatedNote}</p>
    {:else if running || status === "running" || status === "queued"}
      <h3>{status === "outdated" ? m.review.outdatedTitle : m.review.pendingTitle}</h3>
      <div class="bar"><i style:width="{running?.total ? Math.round((running.done / running.total) * 100) : 3}%"></i></div>
      <p class="pending-note">
        {#if running?.state === "paused"}{m.review.pausedNote}{:else if running}{fmt(m.review.pendingProgress, { done: running.done, total: running.total || "…" })}{:else}{m.review.queuedNote}{/if}
      </p>
    {:else if status === "failed"}
      <p class="status-error">{fmt(m.review.failedNote, { error: "" })}</p>
    {:else}
      <p>{m.review.queuedNote}</p>
    {/if}
    {#if !(engine.missing && !running)}
      {#if evals.some((e) => e)}
        <div class="pending-graph"><EvalGraph {evals} marks={[]} current={-1} height={64} onjump={() => {}} /></div>
      {/if}
      <p>{m.review.pendingBody}</p>
    {/if}
  </div>
{/if}

<style>
  /* The panel body does not scroll here: the part above the key moments does, the key
     moments line stays in sight above the foot. */
  :global(.panel-body:has(> .ov-scroll)) {
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  /* Right after the content while it fits; when the panel is too short this part shrinks and
     scrolls, and the key moments line ends up right above the foot. */
  .ov-scroll {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
  }
  .ov-graph {
    padding: var(--space-2) var(--space-6) 10px;
    border-bottom: 1px solid var(--line);
  }
  .phase-strip {
    display: flex;
    margin-top: 5px;
    font-size: var(--text-2xs);
    color: var(--faint);
  }
  .phase-strip > span {
    flex: 1 1 0;
    border-left: 1px solid var(--line-strong);
    padding-left: 6px;
    white-space: nowrap;
    overflow: hidden;
    min-width: 0;
  }
  .phase-strip > span.unreached {
    opacity: 0.55;
  }
  .ph-name {
    display: block;
    text-transform: uppercase;
    letter-spacing: var(--tracking-caps);
    font-weight: var(--weight-bold);
  }
  /* The pawn inline in the number's line, on its baseline. */
  .ph-acc {
    display: inline-block;
    margin: 2px 8px 0 0;
    font: var(--weight-bold) var(--text-sm) var(--font-num);
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .ov-table {
    padding: 0 var(--space-6) var(--space-2);
  }
  .ov-closing {
    padding: 0 var(--space-6) var(--space-4);
  }
  .ov-closing :global(.coach) {
    margin-top: var(--space-3);
  }
  .ov-moments {
    flex: none;
    padding: var(--space-1) 0;
    border-top: 1px solid var(--line);
  }
  .ov-moments .section-head {
    padding: 0 var(--space-6);
    margin-bottom: var(--space-2);
  }
  .ov-moments > summary {
    padding: 10px var(--space-6);
    color: var(--text-2);
  }
  .ov-moments > summary .meta {
    margin: 0 0 0 auto;
    font-weight: var(--weight-regular);
  }
  /* Open, the moments take at most about half the panel and scroll on their own. */
  .ov-moments > .disclosure-body {
    margin-top: 0;
    max-height: 42vh;
    overflow-y: auto;
  }
  .none {
    color: var(--muted);
    font-size: var(--text-md);
    padding: 0 var(--space-6);
  }
  .ov-pending {
    padding: var(--space-8) var(--space-6);
    display: grid;
    gap: var(--space-3);
  }
  .ov-pending h3 {
    font: var(--weight-semibold) var(--text-xl) / var(--leading-snug) var(--font-display);
  }
  .ov-pending p {
    color: var(--muted);
    font-size: var(--text-md);
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: var(--raised);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--accent-text);
    transition: width var(--dur-base) var(--ease-out);
  }
  .pending-graph {
    margin: var(--space-2) 0;
    pointer-events: none;
  }
</style>
