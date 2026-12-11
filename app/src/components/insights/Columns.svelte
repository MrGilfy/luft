<script lang="ts">
  // Share of mistakes per bucket as columns, the rate on top, the bucket and its number of moves
  // below, a thin line for the 95 % range. A bucket under 30 moves is faded; a column with
  // mistakes opens them as a list of moves.
  import { fmt, m } from "../../lib/i18n";
  import type { Bucket } from "../../lib/ipc";

  let { title, axis, buckets, names, open }: {
    title: string;
    axis: string;
    buckets: Bucket[];
    names: Record<string, string>;
    open: (b: Bucket, name: string) => void;
  } = $props();

  const W = 380;
  const H = 196;
  const B = 42;
  const T = 22;
  const BW = 24;
  const FEW = 30;
  const pct1 = (x: number) => `${(Math.round(x * 1000) / 10).toFixed(1)}%`;

  const cols = $derived.by(() => {
    // The scale follows the rates; a range reaching above it is cut at the top.
    const max = Math.max(0.08, ...buckets.map((b) => b.rate)) * 1.15;
    const cw = W / buckets.length;
    const y = (v: number) => H - B - (Math.min(v, max) / max) * (H - B - T);
    return buckets.map((b, i) => {
      const x = i * cw + (cw - BW) / 2;
      const top = y(b.rate);
      return { b, name: names[b.key] ?? b.key, i, cw, x, top, h: H - B - top, low: y(b.low), high: y(b.high) };
    });
  });
</script>

<div>
  <div class="ins-sub-head"><span class="label">{title}</span><span class="aside">{axis}</span></div>
  <svg class="ins-chart ins-cols" viewBox="0 0 {W} {H}" role="img" aria-label={title}>
    <line class="grid" x1="0" x2={W} y1={H - B} y2={H - B} />
    {#each cols as c (c.b.key)}
      {@const label = fmt(m.insights.colTitle, { bad: c.b.bad.length, n: c.b.moves, rate: pct1(c.b.rate), low: pct1(c.b.low), high: pct1(c.b.high) })}
      <g class:few={c.b.moves < FEW}>
        {#if c.b.bad.length}
          <rect
            class="col-hit"
            x={c.i * c.cw + 2}
            y="0"
            width={c.cw - 4}
            height={H - 4}
            rx="6"
            role="button"
            tabindex="0"
            aria-label={`${c.name}: ${label}`}
            onclick={() => open(c.b, c.name)}
            onkeydown={(e) => e.key === "Enter" && open(c.b, c.name)}><title>{label}</title></rect>
        {/if}
        {#if c.b.moves}
          {#if c.h > 0}<path class="col" d="M{c.x},{H - B} V{c.top + 4} q0,-4 4,-4 h{BW - 8} q4,0 4,4 V{H - B} Z" pointer-events="none" />{/if}
          <line class="range" x1={c.x + BW / 2} x2={c.x + BW / 2} y1={c.low} y2={c.high} pointer-events="none" />
          <text class="cap" x={c.x + BW / 2} y={Math.min(c.top, c.high) - 6} text-anchor="middle" pointer-events="none">{pct1(c.b.rate)}</text>
        {/if}
        <text class="col-label" x={c.x + BW / 2} y={H - B + 17} text-anchor="middle" pointer-events="none">{c.name}</text>
        <text class="col-n" x={c.x + BW / 2} y={H - B + 32} text-anchor="middle" pointer-events="none">{fmt(m.insights.colMoves, { n: c.b.moves.toLocaleString("en-GB") })}</text>
      </g>
    {/each}
  </svg>
</div>
