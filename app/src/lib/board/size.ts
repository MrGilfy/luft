// The size of a board: always a whole number of device pixels per square, so every square is
// sharp. The layout (`.board-col` in design/system/components.css) and the board's frame
// (`Board.svelte`) round down to a multiple of `--board-step`, and the board fills the frame.

/** Eight device pixels, one for each square of a row, in CSS pixels. */
export const boardStep = (pixelRatio: number): number => 8 / (pixelRatio || 1);

/** Keeps `--board-step` in line with the display scaling, also when the window moves to a
 *  screen with another one. */
export function followPixelRatio(): void {
  let known = 0;
  const update = () => {
    if (window.devicePixelRatio === known) return;
    known = window.devicePixelRatio;
    document.documentElement.style.setProperty("--board-step", `${boardStep(known)}px`);
    matchMedia(`(resolution: ${known}dppx)`).addEventListener("change", update, { once: true });
  };
  update();
  window.addEventListener("resize", update);
}
