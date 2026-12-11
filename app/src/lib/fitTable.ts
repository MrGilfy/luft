// Keeps a table inside its scroll area (review before the release, 2026-12-09): the Analysis tab's
// move table was cut off on the right with a horizontal scrollbar, also in a wide window at the
// normal text size. A fixed container query cannot know the content: real games have moves such
// as "hxg8=Q+" with a badge, evals such as "−99.9" and times such as "470s", and WebKitGTK sets
// text a little wider than Chromium. So the table is measured instead: when it does not fit, the
// time columns go first (`.no-time`), then the eval columns (`.no-eval`); nothing is cut off.

/** The steps, from the full table to the narrowest. */
const STEPS = [[], ["no-time"], ["no-time", "no-eval"]] as const;
const ALL = ["no-time", "no-eval"];

/** Picks the first step at which `table` fits the width of `area` (its scroll container). */
export function fitStep(table: HTMLElement, area: HTMLElement): number {
  for (let i = 0; i < STEPS.length; i++) {
    table.classList.remove(...ALL);
    table.classList.add(...STEPS[i]);
    // Reading the width forces the layout of this step.
    if (table.scrollWidth <= area.clientWidth - padding(area)) return i;
  }
  return STEPS.length - 1;
}

function padding(area: HTMLElement): number {
  const style = getComputedStyle(area);
  return parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
}

/** Svelte action for the table: re-measured when the area's width or the table's content changes
 *  (another game, the analysis arriving, the text size). */
export function fitTable(table: HTMLElement) {
  const area = table.parentElement;
  if (!area) return {};
  let frame = 0;
  let width = -1;
  const fit = () => {
    frame = 0;
    fitStep(table, area);
    width = area.clientWidth;
  };
  const soon = () => {
    if (!frame) frame = requestAnimationFrame(fit);
  };
  // The area's width: only a real change re-measures (the table's own steps do not change it).
  const resized = new ResizeObserver(() => {
    if (area.clientWidth !== width) soon();
  });
  resized.observe(area);
  // The content: rows, moves, evals and times.
  const changed = new MutationObserver(soon);
  changed.observe(table, { childList: true, subtree: true, characterData: true });
  // The text size changes the root's font size.
  const root = new MutationObserver(soon);
  root.observe(document.documentElement, { attributes: true, attributeFilter: ["style", "data-theme"] });
  fit();
  // Figtree arrives after the first layout.
  void document.fonts?.ready.then(soon);
  return {
    destroy() {
      if (frame) cancelAnimationFrame(frame);
      resized.disconnect();
      changed.disconnect();
      root.disconnect();
    },
  };
}
