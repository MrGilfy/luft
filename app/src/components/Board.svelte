<script lang="ts">
  // The board (chessground, GPL-3.0-or-later) in the Walnut colors. Every arrow is drawn as our
  // own shape (design system, "Arrows"): straight, or L-shaped for knight jumps. chessground
  // keeps the right-click drawing input; its own straight arrows are replaced right away.
  // A pawn reaching the last rank opens the promotion picker: four pieces in a column over
  // the promotion square; Esc or a click beside it takes the move back.
  import { onMount, tick } from "svelte";
  import { Chessground } from "@lichess-org/chessground";
  import type { Api } from "@lichess-org/chessground/api";
  import type { DrawShape } from "@lichess-org/chessground/draw";
  import type { Key } from "@lichess-org/chessground/types";
  import "@lichess-org/chessground/assets/chessground.base.css";
  import "@lichess-org/chessground/assets/chessground.cburnett.css";
  import { arrowSvg, BRUSH_KIND, type ArrowKind } from "../lib/board/arrows";
  import { badgeSvg, type MoveClass } from "../lib/board/badges";
  import { m } from "../lib/i18n";
  import { inApp } from "../lib/ipc";

  export type Promotion = "q" | "r" | "b" | "n";
  const PROMOTIONS: Promotion[] = ["q", "n", "r", "b"];
  const ROLE: Record<Promotion, string> = { q: "queen", r: "rook", b: "bishop", n: "knight" };

  export interface Arrow {
    orig: string;
    dest: string;
    kind: ArrowKind;
  }

  /** A square an explanation names: the piece at stake (`target`) or the one winning it
   *  (`by`); `lost` when the move loses it, `won` when it missed winning it. */
  export interface SquareMark {
    square: string;
    kind: "target" | "by";
    tone: "lost" | "won";
  }

  let {
    fen,
    orientation = "white",
    turn = "white",
    lastMove,
    check = false,
    dests = new Map(),
    arrows = [],
    badge = null,
    marks = [],
    onmove,
    mini = false,
  }: {
    fen: string;
    orientation?: "white" | "black";
    turn?: "white" | "black";
    lastMove?: [string, string];
    check?: boolean;
    dests?: Map<string, string[]>;
    /** Arrows from the app (engine lines, better move, threat). */
    arrows?: Arrow[];
    /** Move-class symbol in the corner of a square (the target square of the move). */
    badge?: { square: string; cls: MoveClass } | null;
    /** Squares named by the explanation of the move. */
    marks?: SquareMark[];
    /** A move on the board; `promotion` is the piece picked when a pawn reaches the last rank. */
    onmove?: (orig: string, dest: string, promotion?: Promotion) => void;
    /** A small board to look at (Insights): no coordinates, no moving or drawing, a larger
     *  class symbol. */
    mini?: boolean;
  } = $props();

  /** Square position in percent of the board, from the viewer's side. */
  function squarePos(square: string): { left: number; top: number } {
    const file = square.charCodeAt(0) - 97;
    const rank = square.charCodeAt(1) - 49;
    return orientation === "white" ? { left: file * 12.5, top: (7 - rank) * 12.5 } : { left: (7 - file) * 12.5, top: rank * 12.5 };
  }

  let el: HTMLDivElement;
  let cg: Api | undefined;
  /** Arrows and circles the user drew on this position. */
  let userShapes: { orig: Key; dest?: Key; brush: string }[] = [];

  const custom = (orig: string, dest: string, kind: ArrowKind): DrawShape => ({
    orig: orig as Key,
    dest: dest as Key,
    customSvg: { html: arrowSvg(orig as Key, dest as Key, kind, orientation) },
  });

  /** User shapes as chessground shapes: arrows as our custom outline, circles as they are. */
  function userDrawShapes(): DrawShape[] {
    return userShapes.map((s) =>
      s.dest && s.dest !== s.orig ? custom(s.orig, s.dest, BRUSH_KIND[s.brush] ?? "better") : { orig: s.orig, brush: s.brush },
    );
  }

  /** chessground added or erased a shape: keep our own list and redraw. */
  function onShapesChange(shapes: DrawShape[]) {
    if (!cg) return;
    if (shapes.length === 0) {
      userShapes = [];
    } else {
      // New shapes come in raw (with a brush, without customSvg); toggling one removes it.
      for (const s of shapes.filter((x) => x.brush && !x.customSvg)) {
        const same = (u: (typeof userShapes)[number]) => u.orig === s.orig && u.dest === s.dest && u.brush === s.brush;
        if (userShapes.some(same)) userShapes = userShapes.filter((u) => !same(u));
        else userShapes = [...userShapes, { orig: s.orig, dest: s.dest, brush: s.brush! }];
      }
    }
    cg.setShapes(userDrawShapes());
  }

  onMount(() => {
    cg = Chessground(el, {
      fen,
      orientation,
      coordinates: !mini,
      viewOnly: mini,
      animation: { enabled: !mini, duration: 160 },
      highlight: { lastMove: true, check: true },
      premovable: { enabled: false },
      draggable: { showGhost: true },
      movable: {
        free: false,
        showDests: true,
        events: { after: (orig, dest) => afterMove(orig, dest) },
      },
      drawable: { enabled: !mini, visible: true, defaultSnapToValidMove: true, onChange: onShapesChange },
    });
    if (!inApp && import.meta.env.DEV && !mini) devPromo = new URLSearchParams(location.search).get("promo");
    return () => cg?.destroy();
  });

  // Dev only, outside the app (screenshots): ?promo=c7c8 opens the picker for that move once
  // a position has a piece on c7.
  let devPromo: string | null = null;

  /** The promotion waiting for a piece: the move and where the column stands. */
  let picking = $state<{ orig: string; dest: string; color: "white" | "black" } | null>(null);
  let pickerEl = $state<HTMLDivElement | null>(null);

  function afterMove(orig: string, dest: string) {
    const piece = cg?.state.pieces.get(dest as Key);
    if (piece?.role === "pawn" && (dest[1] === "8" || dest[1] === "1")) {
      picking = { orig, dest, color: piece.color };
      void tick().then(() => pickerEl?.querySelector<HTMLButtonElement>("button")?.focus());
      return;
    }
    onmove?.(orig, dest);
  }

  function pick(p: Promotion) {
    const at = picking;
    picking = null;
    if (at) onmove?.(at.orig, at.dest, p);
  }

  /** No piece picked: the pawn goes back. */
  function cancelPick() {
    picking = null;
    sync();
  }

  function onPickerKey(e: KeyboardEvent) {
    const key = e.key.toLowerCase();
    if (key === "escape") cancelPick();
    else if ((PROMOTIONS as string[]).includes(key)) pick(key as Promotion);
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const buttons = [...(pickerEl?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
      const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
      buttons[(at + (e.key === "ArrowDown" ? 1 : buttons.length - 1)) % buttons.length]?.focus();
    } else return;
    // The screens' own keys (Esc ends a run, Space skips) stay out of it.
    e.preventDefault();
    e.stopPropagation();
  }

  /** The column hangs from the promotion square towards the middle of the board. */
  const pickerPos = $derived.by(() => {
    if (!picking) return null;
    const p = squarePos(picking.dest);
    const down = p.top === 0;
    return { left: p.left, top: down ? 0 : p.top - 37.5 };
  });

  // Position, legal moves and highlights follow the props. Drawn arrows belong to a position.
  let shownFen = "";
  $effect(() => {
    if (!cg) return;
    if (fen !== shownFen) {
      shownFen = fen;
      userShapes = [];
      cg.setShapes([]);
      picking = null;
    }
    sync();
    const devPawn = devPromo ? cg.state.pieces.get(devPromo.slice(0, 2) as Key) : undefined;
    if (devPromo && devPawn) {
      picking = { orig: devPromo.slice(0, 2), dest: devPromo.slice(2, 4), color: devPawn.color };
      devPromo = null;
    }
  });

  function sync() {
    if (!cg) return;
    cg.set({
      fen,
      orientation,
      turnColor: turn,
      lastMove: lastMove as Key[] | undefined,
      check: check ? turn : false,
      highlight: { lastMove: true, check: true, custom: new Map(marks.map((mk) => [mk.square as Key, `mark-${mk.kind} mark-${mk.tone}`])) },
      movable: { color: onmove ? turn : undefined, dests: dests as Map<Key, Key[]> },
    });
    cg.setAutoShapes(arrows.map((a) => custom(a.orig, a.dest, a.kind)));
    cg.setShapes(userDrawShapes());
  }
</script>

<div class="board-wrap" class:mini>
  <div class="cg-wrap" bind:this={el}></div>
  {#if badge}
    {@const p = squarePos(badge.square)}
    <!-- A third of a square (half on a small board), in the top-right corner of the target
         square; grows with the board. -->
    <svg
      class="sq-badge"
      style:left="{p.left + 12.5 * (mini ? 0.62 : 0.7)}%"
      style:top="{p.top - 12.5 * (mini ? 0.12 : 0.06)}%"
      viewBox="0 0 20 20"
      aria-hidden="true">{@html badgeSvg(badge.cls)}</svg>
  {/if}
  {#if picking && pickerPos}
    {@const order = pickerPos.top === 0 ? PROMOTIONS : [...PROMOTIONS].reverse()}
    <div class="promo-scrim" role="presentation" onclick={cancelPick}></div>
    <div
      class="promo"
      role="toolbar"
      aria-orientation="vertical"
      tabindex="-1"
      aria-label={m.board.promoteTo}
      bind:this={pickerEl}
      style:left="{pickerPos.left}%"
      style:top="{pickerPos.top}%"
      onkeydown={onPickerKey}
    >
      {#each order as p (p)}
        <button title="{m.board.pieces[p]} ({p.toUpperCase()})" aria-label={m.board.pieces[p]} onclick={() => pick(p)}>
          <!-- .cg-wrap only for the piece set's images; it fills the button. -->
          <span class="cg-wrap"><piece class="{ROLE[p]} {picking.color}"></piece></span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .board-wrap {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: var(--board-radius);
    box-shadow: var(--board-shadow);
  }
  .sq-badge {
    position: absolute;
    width: 4.5%;
    height: 4.5%;
    z-index: 10;
    pointer-events: none;
    filter: drop-shadow(0 1px 1px rgb(0 0 0 / 0.45));
  }
  .mini {
    box-shadow: none;
  }
  /* Promotion picker: the board dims, a column of four squares on the promotion file. */
  .promo-scrim {
    position: absolute;
    inset: 0;
    z-index: 20;
    border-radius: var(--board-radius);
    background: var(--scrim);
  }
  .promo {
    position: absolute;
    z-index: 21;
    width: 12.5%;
    height: 50%;
    display: grid;
    grid-template-rows: repeat(4, 1fr);
    border-radius: var(--radius-md);
    /* The light square color, so pieces of either color read as on the board. */
    background: var(--sq-light);
    box-shadow: 0 0 0 1px var(--line-strong), var(--board-shadow);
    overflow: hidden;
  }
  .promo button {
    position: relative;
    border: 0;
    padding: 0;
    background: none;
    cursor: pointer;
  }
  .promo button:hover,
  .promo button:focus-visible {
    background: var(--accent-soft);
    outline: none;
    box-shadow: inset 0 0 0 3px var(--accent-text);
  }
  .promo piece {
    position: absolute;
    inset: 6%;
    width: auto;
    height: auto;
    transform: none;
    pointer-events: none;
  }
  .mini .sq-badge {
    width: 6.5%;
    height: 6.5%;
  }
  .board-wrap :global(.cg-wrap) {
    width: 100%;
    height: 100%;
  }
  /* Squares in the Walnut board colors: a8 light. */
  .board-wrap :global(cg-board) {
    border-radius: var(--board-radius);
    background: conic-gradient(var(--sq-dark) 0 90deg, var(--sq-light) 0 180deg, var(--sq-dark) 0 270deg, var(--sq-light) 0) 0 0 / 25% 25%;
  }
  .board-wrap :global(cg-board square.last-move) {
    background-color: var(--sq-last-move);
  }
  .board-wrap :global(cg-board square.selected) {
    background-color: var(--sq-selected);
  }
  .board-wrap :global(cg-board square.move-dest) {
    background: radial-gradient(var(--sq-dest) 19%, transparent 20%);
  }
  .board-wrap :global(cg-board square.oc.move-dest) {
    background: radial-gradient(transparent 0 79%, var(--sq-dest) 80%);
  }
  .board-wrap :global(cg-board square.move-dest:hover) {
    background: var(--sq-dest);
  }
  /* Explanation marks: shape says which piece, color whether it was lost or missed. */
  .board-wrap :global(cg-board square.mark-lost) {
    --mark: var(--sq-mark-lost);
  }
  .board-wrap :global(cg-board square.mark-won) {
    --mark: var(--sq-mark-won);
  }
  .board-wrap :global(cg-board square.mark-target) {
    box-shadow: inset 0 0 0 3px var(--mark);
  }
  .board-wrap :global(cg-board square.mark-by) {
    outline: 3px dashed var(--mark);
    outline-offset: -4px;
  }
  .board-wrap :global(cg-board square.check) {
    background: radial-gradient(ellipse at center, var(--sq-check) 0%, transparent 75%);
  }
  /* Coordinates: ranks along the left edge, files along the bottom, lower case (notation is
     never transformed), colored for the square they sit on. */
  .board-wrap :global(coords) {
    font: var(--weight-semibold) var(--coord-size) / 1 var(--font-ui);
    opacity: 1;
  }
  .board-wrap :global(coords.files) {
    text-transform: none;
  }
  /* chessground places them with fixed pixel offsets that fit only large boards; on a small
     one they slide out of their squares. Each label sits in its square's corner instead:
     ranks top left, files bottom right. */
  .board-wrap :global(coords.ranks) {
    top: 0;
    left: 3px;
  }
  .board-wrap :global(coords.ranks coord) {
    transform: none;
    padding-top: 2px;
  }
  .board-wrap :global(coords.files) {
    left: 0;
    bottom: 2px;
    height: auto;
  }
  .board-wrap :global(coords.files coord) {
    text-align: right;
    padding-right: 3px;
  }
  .board-wrap :global(.orientation-white coords.ranks coord:nth-child(odd)),
  .board-wrap :global(.orientation-white coords.files coord:nth-child(odd)),
  .board-wrap :global(.orientation-black coords.ranks coord:nth-child(even)),
  .board-wrap :global(.orientation-black coords.files coord:nth-child(even)) {
    color: var(--coord-on-dark);
  }
  .board-wrap :global(.orientation-white coords.ranks coord:nth-child(even)),
  .board-wrap :global(.orientation-white coords.files coord:nth-child(even)),
  .board-wrap :global(.orientation-black coords.ranks coord:nth-child(odd)),
  .board-wrap :global(.orientation-black coords.files coord:nth-child(odd)) {
    color: var(--coord-on-light);
  }
</style>
