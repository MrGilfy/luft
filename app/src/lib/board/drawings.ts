// The user's own arrows and marked squares on a board (right mouse button). No part of
// chessground: its drawing shows a preview while the button is down and cannot be told not to,
// so it stays off and this layer takes the right button alone. Nothing is reported before the
// button is released. The app's own arrows are the board's `arrows` and never come here.

export type DrawColor = "orange" | "red" | "blue" | "green";

/** An arrow, or a marked square when it ends where it starts. */
export interface Drawing {
  from: string;
  to: string;
  color: DrawColor;
}

/** The keys held when the button is released (a MouseEvent has them). */
export interface Modifiers {
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/** An arrow is orange and a square red; Ctrl swaps the two, Shift is green, Alt blue. Alt
 *  comes first: AltGr on Windows reports Ctrl as well. */
export function drawColor(square: boolean, keys: Modifiers): DrawColor {
  if (keys.altKey) return "blue";
  if (keys.shiftKey) return "green";
  return square === keys.ctrlKey ? "orange" : "red";
}

/** Drawn again in the same color: gone. In another color: recolored. */
export function toggleDrawing(list: readonly Drawing[], d: Drawing): Drawing[] {
  const same = (x: Drawing) => x.from === d.from && x.to === d.to;
  const had = list.find(same);
  const rest = list.filter((x) => !same(x));
  return had?.color === d.color ? rest : [...rest, d];
}

/** The square at a point of the board (0 to 1 from its top left corner), null outside. */
export function squareAt(x: number, y: number, orientation: "white" | "black"): string | null {
  if (!(x >= 0 && x < 1 && y >= 0 && y < 1)) return null;
  const col = Math.floor(x * 8);
  const row = Math.floor(y * 8);
  const file = orientation === "white" ? col : 7 - col;
  const rank = orientation === "white" ? 7 - row : row;
  return String.fromCharCode(97 + file) + (rank + 1);
}

/** What the mouse buttons do: right draws, left clears. */
export class Pen {
  list: readonly Drawing[] = [];
  /** Where the right button went down; not drawn until it is up again. */
  private from: string | null = null;

  constructor(private readonly onchange: (list: readonly Drawing[]) => void) {}

  /** A button goes down; `square`: null outside the board. */
  down(button: number, square: string | null) {
    this.from = button === 2 ? square : null;
    if (button === 0 && square) this.clear();
  }

  /** A button goes up; the keys held now decide the color. Outside the board: nothing. */
  up(button: number, square: string | null, keys: Modifiers) {
    if (button !== 2) return;
    const from = this.from;
    this.from = null;
    if (from && square) this.set(toggleDrawing(this.list, { from, to: square, color: drawColor(from === square, keys) }));
  }

  /** A left click or another position: everything drawn goes, a drag under way too. */
  clear() {
    this.from = null;
    if (this.list.length) this.set([]);
  }

  private set(list: readonly Drawing[]) {
    this.list = list;
    this.onchange(list);
  }
}
