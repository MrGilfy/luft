<script lang="ts">
  // Analysis tab: engine lines of the current position (the
  // saved analysis, or the live engine when switched on), the variation the user is in, and the
  // full move list with evaluation and time used per move.
  import { tick } from "svelte";
  import Badge from "./Badge.svelte";
  import { HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { formatScore } from "../lib/board/eval";
  import { fmt, m } from "../lib/i18n";
  import { lineLabels, moveLabel, moveNumberOf } from "../lib/review-labels";
  import { review, type Node } from "../lib/review.svelte";
  import { engine } from "../lib/engine.svelte";
  import EngineMissing from "./EngineMissing.svelte";
  import Explorer from "./Explorer.svelte";
  import { fitTable } from "../lib/fitTable";
  import { scrollEdge } from "../lib/scrollEdge";

  let { live, ontoggle }: { live: boolean; ontoggle: () => void } = $props();

  const g = $derived(review.detail?.game ?? null);
  const node = $derived(review.current);
  const main = $derived(review.root ? review.mainline() : []);
  const result = $derived(review.analysis?.review ?? null);
  const variation = $derived(node ? review.variationStart() : null);
  // The explorer only has the first 15 moves; the game's move from here is marked.
  const EXPLORER_PLIES = 30;
  const gameMove = $derived(node?.children.find((c) => c.main) ?? null);

  // Saved lines of the current position (main line only), White's point of view.
  const saved = $derived.by(() => {
    if (!node || !node.main) return [];
    const white = node.fen.split(" ")[1] === "w";
    return (review.analysis?.lines[node.ply] ?? []).map((l) => ({
      score: { kind: l.score.kind, value: white ? l.score.value : -l.score.value },
      san: review.lineSan(node, l.pv, 10),
      depth: l.depth,
    }));
  });
  /** Stockfish reports its maximum depth (245) once a mate is proven: that is no search depth,
   *  so it is left out. Real searches here reach about 12 to 70. */
  const realDepth = (d: number) => (d > 0 && d < 200 ? d : null);
  const shown = $derived(live ? review.lines.map((l) => ({ score: l.score, san: l.san.slice(0, 10), depth: review.depth })) : saved);
  const depth = $derived(live ? realDepth(review.depth) : (shown.map((l) => realDepth(l.depth)).find((d) => d !== null) ?? null));
  const over = $derived(node ? review.dests().size === 0 : false);

  /** The variation's moves, from its first move to the end of it. */
  const variationNodes = $derived.by(() => {
    if (!variation) return [];
    const out: Node[] = [];
    for (let n: Node | undefined = variation; n; n = n.children[0]) out.push(n);
    return out;
  });

  /** Seconds spent on a move: the side's clock before − after + increment. */
  function spent(i: number): number | null {
    const n = main[i];
    if (n?.clockMs == null) return null;
    const before = main[i - 2]?.clockMs ?? (g?.base_s ?? 0) * 1000;
    return Math.max(0, Math.round((before - n.clockMs) / 1000 + (g?.increment_s ?? 0)));
  }
  const shownClass = (c: string) => PROBLEMS.includes(c as MoveClass) || HIGHLIGHTS.includes(c as MoveClass);

  // Rows of two half-moves; a game starting with Black to move begins with an empty White cell.
  const offset = $derived(review.root?.fen.split(" ")[1] === "b" ? 1 : 0);
  const rowCount = $derived(Math.ceil((main.length + offset) / 2));
  const phaseAt = $derived.by(() => {
    const out = new Map<number, "middlegame" | "endgame">();
    if (result?.middlegame_ply) out.set(result.middlegame_ply, "middlegame");
    if (result?.endgame_ply) out.set(result.endgame_ply, "endgame");
    return out;
  });
  /** Phase that begins with a move of row `r` (its first move is the phase's first move). */
  function phaseInRow(r: number): { key: "middlegame" | "endgame"; ply: number } | null {
    for (const [ply, key] of phaseAt) {
      // The phase begins at the position after `ply` half-moves, so with move ply + 1.
      const first = ply + 1;
      if (Math.floor((first - 1 + offset) / 2) === r && main[first - 1]) return { key, ply: first };
    }
    return null;
  }

  let table = $state<HTMLTableElement>();
  $effect(() => {
    void node;
    void tick().then(() => table?.querySelector(".mv.sel")?.scrollIntoView({ block: "nearest" }));
  });
</script>

<div class="an-engine">
  <div class="section-head">
    <span class="label">{m.review.engineLines}</span>
    <button class="switch" role="switch" aria-checked={live} title={m.review.liveEngineTitle} onclick={ontoggle}>
      {m.review.liveEngine} <span class="kbd">E</span><span class="track"></span>
    </button>
  </div>
  {#if live && (engine.missing || review.engineError === "no engine found")}
    <div class="engine-src"><EngineMissing lead={m.engine.missing.live} /></div>
  {:else if live && review.engineError}
    <p class="status-error">{review.engineError}</p>
  {:else if over}
    <p class="engine-src">{m.review.gameOver}</p>
  {:else if live && review.lines.length === 0}
    <p class="engine-src">{m.review.engineStarting}</p>
  {:else if shown.length === 0}
    <p class="engine-src">{m.review.noLines}</p>
  {:else}
    <p class="engine-src">
      <span class="who">{live ? review.engineName : m.review.savedLines}</span>
      {#if depth !== null}<span class="num">{fmt(m.review.depth, { depth })}</span>{/if}
    </p>
    {#each shown as l, i (i)}
      <div class="an-line">
        <span class="ev">{formatScore(l.score)}</span>
        <p class="line">{#each lineLabels(node?.ply ?? 0, l.san) as t, k (k)}<span class="line-mv">{t}</span>{/each}</p>
      </div>
    {/each}
  {/if}
</div>

{#if node && node.ply < EXPLORER_PLIES}
  <div class="an-explorer">
    <Explorer fen={node.fen} mark={gameMove ? { uci: gameMove.uci ?? "", label: "game", san: gameMove.san } : null} rows={4} compact collapsible />
  </div>
{/if}

{#if variation && variationNodes.length}
  <div class="an-variation">
    <div class="section-head"><span class="label">{m.review.variation}</span></div>
    <p class="line">
      {#each lineLabels(variation.ply - 1, variationNodes.map((n) => n.san ?? "")) as t, i (i)}
        <button class="line-mv" aria-current={variationNodes[i] === node} onclick={() => review.go(variationNodes[i])}>{t}</button>
      {/each}
    </p>
    <div class="actions">
      <button class="btn sm" onclick={() => review.backToMainline()}>{m.review.backToGame}</button>
      <button class="btn sm ghost" onclick={() => review.deleteVariation()}>{m.review.deleteVariation}</button>
    </div>
  </div>
{/if}

<div class="an-moves">
  <div class="section-head"><span class="label">{m.review.moves}</span><span class="meta"><span class="ev">{m.review.movesMetaEval}</span><span class="t">{m.review.movesMetaTime}</span></span></div>
  <div class="an-scroll" use:scrollEdge>
  <table class="move-table" bind:this={table} use:fitTable>
    <thead>
      <tr>
        <th></th><th class="l">{m.review.colWhite}</th><th class="ev">{m.review.colEval}</th><th class="t">{m.review.colTime}</th>
        <th class="l split">{m.review.colBlack}</th><th class="ev">{m.review.colEval}</th><th class="t">{m.review.colTime}</th>
      </tr>
    </thead>
    <tbody>
      {#each Array.from({ length: rowCount }, (_, r) => r) as r (r)}
        {@const phase = phaseInRow(r)}
        {#if phase}
          <tr class="phase-row"><td colspan="7"><span class="phase-tag">{fmt(m.review.phaseFrom, { phase: m.review.phaseNames[phase.key] })} <span class="san">{moveLabel(main[phase.ply - 1])}</span></span></td></tr>
        {/if}
        <tr>
          <td class="no">{moveNumberOf(2 * r + 1 - offset > 0 ? 2 * r + 1 - offset : 1)}</td>
          {#each [2 * r - offset, 2 * r + 1 - offset] as i, k (k)}
            {@const n = i >= 0 ? main[i] : undefined}
            {#if n}
              {@const x = review.moveReview(n)}
              {@const ev = review.evalAt(n)}
              {@const t = spent(i)}
              <td class:split={k === 1}>
                <button class="mv" class:sel={n === node} onclick={() => review.go(n)}>{n.san}{#if x && shownClass(x.class)}<Badge cls={x.class as MoveClass} />{/if}</button>
              </td>
              <td class="ev">{ev ? formatScore(ev) : ""}</td>
              <td class="t" class:slow={t !== null && t >= 10 && t >= ((g?.base_s ?? 0) / 20)}>{t !== null ? `${t}s` : ""}</td>
            {:else}
              <td class:split={k === 1} colspan="3"></td>
            {/if}
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  </div>
</div>
