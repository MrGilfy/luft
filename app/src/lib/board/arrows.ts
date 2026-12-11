// Arrow geometry from the design system ("Arrows" in design-system.md): one closed outline
// per arrow, straight for every move except knight jumps, which are L-shaped (long leg first).
// Units are squares.

import type { Key } from "@lichess-org/chessground/types";

export const ARROW = { shaft: 0.16, head: 0.42, headWidth: 0.6, inset: 0.18 };

export type ArrowKind = "better" | "threat" | "blue" | "yellow" | "engine" | "engine-alt";

export function arrowPoints(sx: number, sy: number, ex: number, ey: number): [number, number][] {
  const { head, shaft, headWidth, inset } = ARROW;
  const h = shaft / 2;
  const hw = headWidth / 2;
  const dx = ex - sx;
  const dy = ey - sy;
  const knight = (Math.abs(dx) === 1 && Math.abs(dy) === 2) || (Math.abs(dx) === 2 && Math.abs(dy) === 1);
  if (!knight) {
    const len = Math.hypot(dx, dy);
    const ux = dx / len;
    const uy = dy / len;
    const px = -uy;
    const py = ux;
    const bx = ex - ux * head;
    const by = ey - uy * head;
    const s0x = sx + ux * inset;
    const s0y = sy + uy * inset;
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
  const s0x = sx + u1x * inset;
  const s0y = sy + u1y * inset;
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
  return `<polygon points="${points}" style="fill: var(--arrow-${kind})"/>`;
}

/** chessground's four user brushes in our arrow colors. */
export const BRUSH_KIND: Record<string, ArrowKind> = {
  green: "better",
  red: "threat",
  blue: "blue",
  yellow: "yellow",
};
