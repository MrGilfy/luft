<script lang="ts">
  // Luft's mark: the app icon's 32 px drawing (design/icon/2-wind@32.svg) moved onto a 26 px
  // canvas, so every straight edge stays on a whole pixel. Colors: the --brand-* tokens.
</script>

<svg width="26" height="26" viewBox="0 0 26 26" aria-hidden="true">
  <rect x="1" y="2" width="24" height="24" rx="4" style="fill: var(--brand-side)" />
  <rect x="1" y="1" width="24" height="24" rx="4" style="fill: var(--brand-amber)" />
  <path d="M13 1 H21 A4 4 0 0 1 25 5 V13 H13 Z" style="fill: var(--brand-walnut)" />
  <path d="M1 13 H13 V25 H5 A4 4 0 0 1 1 21 Z" style="fill: var(--brand-walnut)" />
  <g fill="none" stroke-width="2" stroke-linecap="round" style="stroke: var(--brand-air)">
    <path d="M5 9 H10 A2.5 2.5 0 1 0 7.65 5.64" />
    <path d="M4 13 H19 A2.5 2.5 0 1 0 16.65 9.64" />
    <path d="M8 17 H15 A2.5 2.5 0 1 1 12.65 20.36" />
  </g>
</svg>
