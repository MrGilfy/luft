<script lang="ts">
  // A position from one of the user's games as a small board: the move as the last move, the
  // class symbol on its target square when the board shows the position after it, an arrow for
  // the opponent's reply that used the mistake (red) or the move the user had (green). Opens
  // the review at that move.
  import { app } from "../../lib/app.svelte";
  import type { ArrowKind } from "../../lib/board/arrows";
  import { shortDate } from "../../lib/format";
  import { fmt, m } from "../../lib/i18n";
  import type { MiniBoard } from "../../lib/ipc";
  import Badge from "../Badge.svelte";
  import Board from "../Board.svelte";

  let { board, arrow = null }: { board: MiniBoard; arrow?: ArrowKind | null } = $props();

  const squares = (uci: string): [string, string] => [uci.slice(0, 2), uci.slice(2, 4)];
  /** The move's number and its dots: the FEN's full-move count, one lower after a black move. */
  const moveNo = $derived.by(() => {
    const full = Number(board.fen.split(" ")[5]) || 1;
    const black = board.color === "black";
    return `${board.badge && black ? full - 1 : full}${black ? "…" : "."}`;
  });
  const label = $derived(`${shortDate(board.played_at)}, ${board.opponent}, ${fmt(m.insights.boardMove, { n: moveNo })} ${m.classes[board.class]}`);
  const open = () => app.openReview(board.game, board.ply);
</script>

<figure class="ins-mb">
  <div class="ins-mb-board" role="button" tabindex="0" title={m.insights.boardTitle} aria-label={label} onclick={open} onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), open())}>
    <Board
      mini
      fen={board.fen}
      orientation={board.color}
      lastMove={board.last ? squares(board.last) : undefined}
      arrows={board.arrow && arrow ? [{ orig: board.arrow.slice(0, 2), dest: board.arrow.slice(2, 4), kind: arrow }] : []}
      badge={board.badge && board.last ? { square: board.last.slice(2, 4), cls: board.class } : null} />
  </div>
  <figcaption>
    <span class="who"><span class="opp" title={board.opponent}>{board.opponent}</span><span class="dim">{shortDate(board.played_at)}</span></span>
    <span class="meta">{fmt(m.insights.boardMove, { n: moveNo })} <Badge cls={board.class} /> {m.classes[board.class]}</span>
  </figcaption>
</figure>
