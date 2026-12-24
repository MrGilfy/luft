// Move-class symbols (design system, "Move quality"): every class is the same round badge, the glyph carries the
// meaning (annotation signs !!, !, ?!, ?, ?? or a pictogram, all drawn as paths), the color repeats it.
// 20×20 viewBox; colors from --c-<class> tokens via style, because var() in SVG presentation
// attributes is not reliable in WebKitGTK and WebView2.

export type MoveClass =
  | "brilliant"
  | "great"
  | "best"
  | "excellent"
  | "good"
  | "book"
  | "forced"
  | "inaccuracy"
  | "mistake"
  | "miss"
  | "blunder";

export const CLASSES: MoveClass[] = [
  "brilliant",
  "great",
  "best",
  "excellent",
  "good",
  "book",
  "forced",
  "inaccuracy",
  "mistake",
  "miss",
  "blunder",
];

/** Classes that point at a problem: marked in the graph and the move list, retried, counted by Next mistake. */
export const PROBLEMS: MoveClass[] = ["inaccuracy", "mistake", "miss", "blunder"];
/** Classes worth a symbol in the graph and the move list besides the problems. */
export const HIGHLIGHTS: MoveClass[] = ["brilliant", "great"];
/** Classes after which the review offers the engine's best move ("Show best move", B). */
export const BEST_SHOWN: MoveClass[] = [...PROBLEMS, "excellent", "good"];

const INK = "var(--badge-ink)";

/** A drawn sign: round caps, ink color. */
function stroke(d: string, width = 2.2): string {
  return `<path d="${d}" style="fill: none; stroke: ${INK}; stroke-width: ${width}; stroke-linecap: round; stroke-linejoin: round"/>`;
}

// Annotation signs drawn as paths, not text: crisp at 22 px and independent of the font.
// One sign spans y 4.4–16 around x = 10; pairs are scaled down and set side by side.
const BANG = `<rect x="8.8" y="4.4" width="2.4" height="7.4" rx="1.2" style="fill: ${INK}"/><circle cx="10" cy="14.6" r="1.4" style="fill: ${INK}"/>`;
const QUERY =
  `<path d="M7.6 7.4C7.6 5.2 12.4 4.6 12.4 7.4C12.4 9.4 10 9.4 10 11.8" style="fill: none; stroke: ${INK}; stroke-width: 2.3; stroke-linecap: round; stroke-linejoin: round"/>` +
  `<circle cx="10" cy="14.6" r="1.4" style="fill: ${INK}"/>`;

/** A sign shifted by dx and scaled around its center. */
function place(sign: string, dx: number, scale: number): string {
  return `<g transform="translate(${dx} 0) translate(10 10.2) scale(${scale}) translate(-10 -10.2)">${sign}</g>`;
}

const GLYPHS: Record<MoveClass, string> = {
  brilliant: place(BANG, -2.3, 0.9) + place(BANG, 2.3, 0.9),
  great: BANG,
  // A target, hit in the middle: the engine's first choice.
  best: `<circle cx="10" cy="10" r="4.7" style="fill: none; stroke: ${INK}; stroke-width: 2"/><circle cx="10" cy="10" r="1.8" style="fill: ${INK}"/>`,
  excellent: stroke("M3.9 10.3l2.5 2.6 4.6-5.2") + stroke("M9 10.6l2.3 2.3 4.8-5.3"),
  good: stroke("M5.6 10.3l3 3 5.8-6.1", 2.4),
  // An open book (own drawing): opening theory.
  book: `<path d="M9.3 6.6C7.7 5.7 5.9 5.5 4.4 5.9v7.9c1.5-.4 3.3-.2 4.9.7z M10.7 6.6c1.6-.9 3.4-1.1 4.9-.7v7.9c-1.5-.4-3.3-.2-4.9.7z" style="fill: ${INK}"/>`,
  forced: stroke("M5.4 10h8.4M10.6 6.6l3.4 3.4-3.4 3.4"),
  inaccuracy: place(QUERY, -2.2, 0.82) + place(BANG, 3.6, 0.82),
  mistake: QUERY,
  // An empty target with a slash: the chance left unused.
  miss: `<circle cx="10" cy="10" r="4.6" style="fill: none; stroke: ${INK}; stroke-width: 2"/>` + stroke("M6.6 13.4l6.8-6.8", 2),
  blunder: place(QUERY, -3.4, 0.82) + place(QUERY, 3.4, 0.82),
};

/** Inner SVG markup of a symbol (for a 20×20 viewBox). The ring stays 1.3 px at every size. */
export function badgeSvg(cls: MoveClass): string {
  return (
    `<circle cx="10" cy="10" r="9.3" vector-effect="non-scaling-stroke" style="fill: var(--c-${cls}); stroke: var(--badge-ring); stroke-width: 1.3px"/>` +
    GLYPHS[cls]
  );
}
