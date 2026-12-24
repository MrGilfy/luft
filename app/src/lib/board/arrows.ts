// Arrow geometry from the design system ("Arrows" in design-system.md): one closed outline
// per arrow, straight for every move except knight jumps, which are L-shaped (long leg first).
// Units are squares.

import type { Key } from "@lichess-org/chessground/types";

interface Shape {
  shaft: number;
  head: number;
  headWidth: number;
}

/** The app's arrows: slim, with a light contour. */
export const ARROW: Shape = { shaft: 0.13, head: 0.4, headWidth: 0.5 };
/** The user's own: broader, plain color, so the two are told apart in the same color too. */
export const OWN_ARROW: Shape = { shaft: 0.21, head: 0.44, headWidth: 0.62 };

/** From the start square's center to the start of the shaft, along the arrow: the same in every
 *  direction, so a circle around the center and not the edge of the square. */
export const START = 0.36;
/** The head of an arrow to the next square, as a share of the usual one. */
const SHORT = 0.72;

export type ArrowKind = "better" | "threat" | "yellow" | "engine" | "engine-alt";

/** The outline between two square centers. It starts a little off the center of the start square
 *  (`START`), and its tip is the center of the target square. */
export function arrowPoints(sx: number, sy: number, ex: number, ey: number, shape: Shape = ARROW): [number, number][] {
  const dx = ex - sx;
  const dy = ey - sy;
  // To the next square there is little room to draw in: a smaller head, so a shaft is left.
  const short = Math.max(Math.abs(dx), Math.abs(dy)) === 1;
  const head = short ? shape.head * SHORT : shape.head;
  const h = shape.shaft / 2;
  const hw = (short ? shape.headWidth * SHORT : shape.headWidth) / 2;
  const knight = (Math.abs(dx) === 1 && Math.abs(dy) === 2) || (Math.abs(dx) === 2 && Math.abs(dy) === 1);
  if (!knight) {
    const len = Math.hypot(dx, dy);
    const ux = dx / len;
    const uy = dy / len;
    const px = -uy;
    const py = ux;
    const bx = ex - ux * head;
    const by = ey - uy * head;
    const s0x = sx + ux * START;
    const s0y = sy + uy * START;
    return [
      [s0x + px * h, s0y + py * h],
      [bx + px * h, by + py * h],
      [bx + px * hw, by + py * hw],
      [ex, ey],
      [bx - px * hw, by - py * hw],
      [bx - px * h, by - py * h],
      [s0x - px * h, s0y - py * h],
    ];
  }
  // Corner of the L; unit vectors of both legs and their normals.
  const longX = Math.abs(dx) === 2;
  const cx = longX ? ex : sx;
  const cy = longX ? sy : ey;
  const u1x = Math.sign(cx - sx);
  const u1y = Math.sign(cy - sy);
  const u2x = Math.sign(ex - cx);
  const u2y = Math.sign(ey - cy);
  const n1x = -u1y;
  const n1y = u1x;
  const n2x = -u2y;
  const n2y = u2x;
  const s0x = sx + u1x * START;
  const s0y = sy + u1y * START;
  const bx = ex - u2x * head;
  const by = ey - u2y * head;
  return [
    [s0x + n1x * h, s0y + n1y * h],
    [cx + (n1x + n2x) * h, cy + (n1y + n2y) * h],
    [bx + n2x * h, by + n2y * h],
    [bx + n2x * hw, by + n2y * hw],
    [ex, ey],
    [bx - n2x * hw, by - n2y * hw],
    [bx - n2x * h, by - n2y * h],
    [cx - (n1x + n2x) * h, cy - (n1y + n2y) * h],
    [s0x - n1x * h, s0y - n1y * h],
  ];
}

/** File and rank (0–7) of a square. */
function coords(key: Key): [number, number] {
  return [key.charCodeAt(0) - 97, key.charCodeAt(1) - 49];
}

/**
 * The arrow as chessground `customSvg` html. chessground places a custom shape in a box over
 * the origin square with a 100×100 viewBox (overflow visible), so 100 units are one square
 * and the origin square's center is (50, 50).
 */
export function arrowSvg(orig: Key, dest: Key, kind: ArrowKind, orientation: "white" | "black"): string {
  const [of, or] = coords(orig);
  const [df, dr] = coords(dest);
  const flip = orientation === "white" ? 1 : -1;
  const ex = (df - of) * flip;
  const ey = (or - dr) * flip;
  const points = arrowPoints(0, 0, ex, ey)
    .map(([x, y]) => `${(50 + x * 100).toFixed(1)},${(50 + y * 100).toFixed(1)}`)
    .join(" ");
  return `<polygon class="app-arrow" points="${points}" style="fill: var(--arrow-${kind})"/>`;
}

/** The user's arrow as `points` in a drawing of the whole board, eight units wide. */
export function ownArrowPoints(from: string, to: string, orientation: "white" | "black"): string {
  const at = (square: string): [number, number] => {
    const [f, r] = coords(square as Key);
    return orientation === "white" ? [f + 0.5, 7.5 - r] : [7.5 - f, r + 0.5];
  };
  return arrowPoints(...at(from), ...at(to), OWN_ARROW)
    .map((p) => p.map((v) => v.toFixed(3)).join(","))
    .join(" ");
}
