<script lang="ts">
  // Evaluation over the game (White's winning chances), with notable moves as small dots in
  // their class color (the full symbol on hover) and the current move. A click jumps to that
  // move. Dots keep a minimum gap: a cluster of close moves is spread out around its center.
  import { badgeSvg, type MoveClass } from "../lib/board/badges";
  import { winningChances, type Score } from "../lib/board/eval";
  import { spread } from "../lib/board/graph";
  import { m } from "../lib/i18n";

  let {
    evals,
    marks,
    current,
    height = 56,
    phases = [],
    onjump,
  }: {
    /** Per position (0 = start), White's point of view; `null` where unknown. */
    evals: (Score | null)[];
    /** Move symbols by ply (1 = first move). */
    marks: { ply: number; cls: MoveClass }[];
    current: number;
    height?: number;
    /** Positions where a new phase begins (middlegame, endgame), drawn as quiet lines. */
    phases?: number[];
    onjump: (ply: number) => void;
  } = $props();

  let width = $state(360);
  const DOT = 3.5;
  const GAP = 2 * DOT + 2;
  /** Room above and below the curve: a dot (with its outline) and some air, so none is clipped. */
  const padY = DOT + 3.5;
  const n = $derived(Math.max(evals.length, 2));
  /** The full width: the first move at the left edge, the last at the right edge. */
  const x = (i: number) => (i / (n - 1)) * width;
  const y = (wc: number) => height / 2 - wc * (height / 2 - padY);

  const points = $derived.by(() => {
    let last = 0;
    return evals.map((e, i) => {
      if (e) last = winningChances(e);
      return [x(i), y(last)] as [number, number];
    });
  });
  const line = $derived(points.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join(" "));
  const area = $derived(points.length ? `${line} L ${x(points.length - 1).toFixed(1)} ${height} L ${x(0).toFixed(1)} ${height} Z` : "");

  /** Dot positions: on the curve at their move, spread sideways where they would overlap. */
  const dots = $derived.by(() => {
    const list = marks.filter((mk) => points[mk.ply]).sort((a, b) => a.ply - b.ply);
    const xs = spread(list.map((mk) => points[mk.ply][0]), GAP, DOT + 1, width - DOT - 1);
    return list.map((mk, i) => ({ ...mk, x: xs[i], y: points[mk.ply][1] }));
  });
  let hover = $state<number | null>(null);
  const hovered = $derived(dots.find((d) => d.ply === hover) ?? null);

  function click(e: MouseEvent) {
    const rect = (e.currentTarget as SVGElement).getBoundingClientRect();
    const i = Math.round(((e.clientX - rect.left) / rect.width) * (n - 1));
    onjump(Math.max(0, Math.min(evals.length - 1, i)));
  }
</script>

<div class="eval-graph" bind:clientWidth={width}>
  <!-- Mouse shortcut only: the keyboard steps through the game with ← / → and N. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <svg {width} {height} viewBox="0 0 {width} {height}" role="img" aria-label={m.review.graph} onclick={click}>
    <rect class="bg" x="0" y="0" {width} {height} />
    <path class="area" d={area} />
    {#each phases as p (p)}
      {#if p > 0 && p < n}<line class="phase" x1={x(p - 0.5)} x2={x(p - 0.5)} y1="0" y2={height} />{/if}
    {/each}
    <line class="mid" x1="0" x2={width} y1={height / 2} y2={height / 2} />
    <path class="line" d={line} />
    {#if current > 0 && current < points.length}
      <line class="cur" x1={points[current][0]} x2={points[current][0]} y1="0" y2={height} />
    {/if}
    {#each dots as d (d.ply)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <g
        class="dot"
        onmouseenter={() => (hover = d.ply)}
        onmouseleave={() => (hover = null)}
        onclick={(e) => {
          e.stopPropagation();
          onjump(d.ply);
        }}
      >
        <circle class="hit" cx={d.x} cy={d.y} r={GAP / 2} />
        <circle cx={d.x} cy={d.y} r={DOT} style:fill="var(--c-{d.cls})" />
      </g>
    {/each}
    {#if hovered}
      {@const size = 20}
      <svg
        class="pop"
        x={Math.min(Math.max(hovered.x - size / 2, 0), width - size)}
        y={Math.min(Math.max(hovered.y - size / 2, 0), height - size)}
        width={size}
        height={size}
        viewBox="0 0 20 20"
        role="img"
        aria-label={m.classes[hovered.cls]}
      >
        {@html badgeSvg(hovered.cls)}
      </svg>
    {/if}
  </svg>
</div>

<style>
  .eval-graph {
    width: 100%;
    cursor: pointer;
  }
  svg {
    display: block;
    border-radius: var(--radius-xs);
  }
  .bg {
    fill: var(--graph-black);
  }
  .area {
    fill: var(--graph-white);
  }
  .mid {
    stroke: var(--graph-mid);
    stroke-dasharray: 3 3;
    stroke-width: 1;
  }
  .line {
    fill: none;
    stroke: var(--graph-mid);
    stroke-width: 1;
  }
  .phase {
    stroke: var(--graph-mid);
    stroke-width: 1;
    opacity: 0.5;
  }
  .dot circle:not(.hit) {
    stroke: var(--graph-black);
    stroke-width: 1;
  }
  .dot .hit {
    fill: transparent;
  }
  .pop {
    pointer-events: none;
    filter: drop-shadow(0 1px 1px rgb(0 0 0 / 0.4));
  }
  .cur {
    stroke: var(--accent-text);
    stroke-width: 2;
  }
</style>
