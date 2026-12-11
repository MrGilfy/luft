<script lang="ts">
  // A small trend line in the accent, ending in a dot (no axes: the number beside it says it).
  let { values, width = 132, height = 36 }: { values: number[]; width?: number; height?: number } = $props();
  const shape = $derived.by(() => {
    if (values.length < 2) return null;
    const lo = Math.min(...values);
    const span = Math.max(...values) - lo || 1;
    const x = (i: number) => 2 + (i / (values.length - 1)) * (width - 8);
    const y = (v: number) => 3 + (1 - (v - lo) / span) * (height - 6);
    const last = values.length - 1;
    return { d: values.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join(""), cx: x(last), cy: y(values[last]) };
  });
</script>

{#if shape}
  <svg class="ins-spark" {width} {height} viewBox="0 0 {width} {height}" aria-hidden="true">
    <path d={shape.d} /><circle cx={shape.cx} cy={shape.cy} r="3.5" />
  </svg>
{/if}
