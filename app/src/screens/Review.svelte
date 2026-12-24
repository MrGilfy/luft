<script lang="ts">
  // Review of one game: board with eval bar and player bars; the panel has a
  // head (back, metadata in one line, tabs Review / Analysis, flip, a small menu), a body (the
  // summary, then move by move after "Start review", or the Analysis tab) and a foot with the
  // large buttons (Start review, or Back / Next / Next mistake; in a variation Back to game).
  import { onMount, untrack } from "svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Copy from "@lucide/svelte/icons/copy";
  import Lightbulb from "@lucide/svelte/icons/lightbulb";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import Board, { type Arrow, type SquareMark } from "../components/Board.svelte";
  import EvalBar from "../components/EvalBar.svelte";
  import PlayOn from "../components/PlayOn.svelte";
  import GameMarks from "../components/GameMarks.svelte";
  import ReviewAnalysis from "../components/ReviewAnalysis.svelte";
  import ReviewMove from "../components/ReviewMove.svelte";
  import ReviewOverview from "../components/ReviewOverview.svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { engine } from "../lib/engine.svelte";
  import { app } from "../lib/app.svelte";
  import { BEST_SHOWN, HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { moveMarks } from "../lib/explain";
  import { headDay, playedDate, timeControl } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type Side } from "../lib/ipc";
  import { playOn } from "../lib/playOn.svelte";
  import { review, setupPosition, type Node } from "../lib/review.svelte";
  import { soundFor, sounds } from "../lib/sound";
  import { scrollEdge } from "../lib/scrollEdge";

  let { id }: { id: number } = $props();

  $effect(() => {
    const gameId = id;
    untrack(() => {
      playOn.stop();
      void review.open(gameId, app.reviewPly);
      app.reviewPly = null;
    });
  });

  // What the coach says is kept with the game: opened again, it reads the same.
  $effect(() => review.rememberCoach());

  const g = $derived(review.detail?.game ?? null);
  const node = $derived(review.current);
  const site = $derived(g && g.source !== "pgn" && g.url ? m.sites[g.source] : null);
  const clocks = $derived(node ? review.clocks() : { white: null, black: null });
  const live = $derived(review.engineOn ? review.lines[0] : undefined);
  const result = $derived(review.analysis?.review ?? null);
  // On a line instead of the game nothing on the board is about the game's move.
  const mr = $derived(review.line ? null : review.moveReview(node));
  /** Moves on the board that were not played in the game (a line, or a variation of yours). */
  const variation = $derived(!!review.line || (!!node && !node.main));
  const overview = $derived(review.tab === "review" && !review.started);

  // The live engine runs only while its switch is on and the Analysis tab is shown.
  let liveWanted = $state(false);
  $effect(() => {
    const on = liveWanted && review.tab === "analysis";
    untrack(() => {
      if (on !== review.engineOn) review.setEngine(on);
    });
  });

  // Sounds: the move arrived at, for every step through the moves (keys, buttons, the move
  // list, a line); not when a game opens. The last move of the game sounds as its end.
  let heard: { root: Node | null; node: Node | null } = { root: null, node: null };
  $effect(() => {
    const n = review.current;
    const root = review.root;
    untrack(() => {
      const before = heard;
      heard = { root, node: n };
      // The position a line starts from is only passed through: the line's first move sounds.
      if (review.leading) return;
      if (!n?.san || !before.node || before.root !== root || before.node === n) return;
      sounds.step(soundFor(n.san, n.main && !n.children.some((c) => c.main)));
    });
  });

  // Playing on from a mistake: the board, the keys and the foot are the exercise's, without the
  // evaluation bar and the engine's arrows (they would give the solution away).
  const drill = $derived(playOn.on);
  const drillNode = $derived(drill ? playOn.node() : null);
  const drillArrows = $derived<Arrow[]>(playOn.arrow ? [{ orig: playOn.arrow[0], dest: playOn.arrow[1], kind: "better" }] : []);
  const drillMarks = $derived<SquareMark[]>(playOn.hintSquare ? [{ square: playOn.hintSquare, kind: "target", tone: "won" }] : []);

  let menuOpen = $state(false);
  let copyState = $state<"idle" | "copied" | "failed">("idle");

  const evalShown = $derived(live?.score ?? (review.line ? review.lineScore() : review.evalAt(node)));

  const arrows = $derived.by((): Arrow[] => {
    if (review.tab === "analysis") {
      if (!review.engineOn) return [];
      return review.lines
        .filter((l) => l.pv.length > 0)
        .map((l, i) => ({ orig: l.pv[0].slice(0, 2), dest: l.pv[0].slice(2, 4), kind: i === 0 ? "engine" : "engine-alt" }));
    }
    // Review mode: after a mistake the opponent's best reply (red); the better move (green), also
    // after an Excellent or Good move, only with the setting "Right away".
    if (overview || !mr || !node) return [];
    const cls = mr.class as MoveClass;
    const out: Arrow[] = [];
    if (mr.best_uci && review.bestAtOnce && BEST_SHOWN.includes(cls)) out.push({ orig: mr.best_uci.slice(0, 2), dest: mr.best_uci.slice(2, 4), kind: "better", label: m.review.arrowBest });
    const reply = PROBLEMS.includes(cls) ? review.analysis?.lines[node.ply]?.[0]?.pv[0] : undefined;
    if (reply) out.push({ orig: reply.slice(0, 2), dest: reply.slice(2, 4), kind: "threat", label: fmt(m.review.arrowReply, { move: node.san ?? "" }) });
    return out;
  });

  /** Squares the explanation of the current move names (on the move itself only). */
  const squareMarks = $derived.by((): SquareMark[] => {
    if (review.tab !== "review" || overview || !mr || !node) return [];
    const marks = [...PROBLEMS, ...HIGHLIGHTS].includes(mr.class as MoveClass) ? moveMarks(review.facts(node)) : null;
    // A coach names a piece by its kind alone: the board shows which of two it means.
    const named = marks || !node.main ? undefined : review.voiced?.marks.get(node.ply);
    if (named) return [{ square: named.square, kind: "target", tone: named.yours && PROBLEMS.includes(mr.class as MoveClass) ? "lost" : "won" }];
    if (!marks) return [];
    const out: SquareMark[] = [];
    if (marks.target) out.push({ square: marks.target, kind: "target", tone: marks.tone });
    if (marks.by && marks.by !== marks.target) out.push({ square: marks.by, kind: "by", tone: marks.tone });
    return out;
  });

  /** The header's date: the day (the time of day in its tooltip), or as exact as it is known. */
  const headDate = $derived(g ? (g.date_precision === "day" || g.date_precision === "time" ? headDay(g.played_at) : playedDate(g.played_at, g.date_precision)) : "");

  function opponent(): string {
    if (!g) return "";
    if (g.user_color === "white") return g.black.name;
    if (g.user_color === "black") return g.white.name;
    return `${g.white.name} – ${g.black.name}`;
  }
  function opponentRating(): number | null {
    if (!g || !g.user_color) return null;
    const p = g.user_color === "white" ? g.black : g.white;
    return p.rating_before ?? p.rating_after;
  }

  function clock(ms: number | null): string {
    if (ms === null) return "";
    const s = Math.floor(ms / 1000);
    const h = Math.floor(s / 3600);
    const mm = Math.floor((s % 3600) / 60);
    const ss = String(s % 60).padStart(2, "0");
    return h > 0 ? `${h}:${String(mm).padStart(2, "0")}:${ss}` : `${mm}:${ss}`;
  }

  async function openOnPlatform() {
    menuOpen = false;
    if (!g) return;
    const platform = await ipc.gameOpen(g.id);
    if (platform) app.playOn(platform);
  }

  async function copyPgn() {
    if (!review.detail) return;
    try {
      await ipc.copyText(review.detail.pgn);
      copyState = "copied";
    } catch {
      copyState = "failed";
    }
    setTimeout(() => {
      copyState = "idle";
      menuOpen = false;
    }, 1200);
  }

  function back() {
    playOn.stop();
    review.close();
    app.closeReview();
  }

  function toggleLive() {
    liveWanted = !liveWanted;
    review.tab = "analysis";
  }

  /** Esc: closes the menu, ends a line or a variation, else back to the list. */
  function escape() {
    if (menuOpen) menuOpen = false;
    else if (playOn.on) playOn.escape();
    else if (!review.escape()) back();
  }

  onMount(() => {
    review.startEvents();
    analysis.start();
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      // While you play on, only the exercise's own keys.
      const drillKeys: Record<string, () => void> = {
        h: () => void playOn.hint(),
        f: () => review.flip(),
        Escape: escape,
        ArrowLeft: () => playOn.goTo(playOn.at - 1),
        ArrowRight: () => playOn.goTo(playOn.at + 1),
        Home: () => playOn.goTo(0),
        End: () => playOn.goTo(playOn.moves.length - 1),
      };
      const keys: Record<string, () => void> = playOn.on ? drillKeys : {
        p: () => void playOn.start(),
        ArrowLeft: () => review.prev(),
        ArrowRight: () => (overview ? review.startReview() : review.next()),
        Home: () => review.first(),
        End: () => review.last(),
        f: () => review.flip(),
        e: toggleLive,
        t: () => (review.tab = review.tab === "analysis" ? "review" : "analysis"),
        n: () => review.nextMistake(),
        // From the summary there is no move to ask about yet.
        b: () => void (overview || review.showBest()),
        s: () => void (overview || review.showHow()),
        Enter: () => {
          if (overview && result) review.startReview();
        },
        Escape: escape,
      };
      const action = keys[e.key];
      if (!action) return;
      // Enter keeps working on focused buttons.
      if (e.key === "Enter" && e.target instanceof HTMLButtonElement) return;
      e.preventDefault();
      action();
    };
    const onClick = (e: MouseEvent) => {
      if (menuOpen && !(e.target as Element).closest(".menu-wrap")) menuOpen = false;
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("click", onClick);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("click", onClick);
      // Leaving the review, for Play too, ends playing on.
      playOn.stop();
      review.setEngine(false);
    };
  });

  const top = $derived<Side>(review.orientation === "white" ? "black" : "white");
  const bottom = $derived<Side>(review.orientation);
</script>

{#snippet playerBar(side: Side)}
  {@const p = g ? g[side] : null}
  <div class="player indent">
    <span class="avatar">{(p?.name ?? "?").slice(0, 1).toUpperCase()}</span>
    <span class="name" title={p?.name}>{p?.name ?? ""}</span>
    {#if p && (p.rating_before ?? p.rating_after)}<span class="rating">{p.rating_before ?? p.rating_after}</span>{/if}
    {#if clocks[side] !== null}<span class="clock">{clock(clocks[side])}</span>{/if}
  </div>
{/snippet}

<section class="screen rv" aria-label={m.review.title}>
  <div class="stage">
    {#if review.error}
      <p class="status-error" role="alert">{fmt(m.review.loadError, { error: review.error })}</p>
    {:else if node && review.root}
      <div class="board-col">
        {@render playerBar(top)}
        {#if drillNode}
          {@const pos = setupPosition(drillNode.fen)}
          <div class="board-row variation">
            <span aria-hidden="true"></span>
            <Board
              fen={drillNode.fen}
              orientation={review.orientation}
              turn={pos.turn}
              lastMove={drillNode.uci ? [drillNode.uci.slice(0, 2), drillNode.uci.slice(2, 4)] : undefined}
              check={pos.isCheck()}
              dests={playOn.dests()}
              arrows={drillArrows}
              marks={drillMarks}
              onmove={(orig, dest, promotion) => playOn.play(orig, dest, promotion)}
            />
          </div>
        {:else}
          <div class="board-row" class:variation={variation && !overview}>
            <EvalBar score={evalShown} orientation={review.orientation} />
            <Board
              fen={node.fen}
              orientation={review.orientation}
              turn={review.turn()}
              lastMove={node.uci ? [node.uci.slice(0, 2), node.uci.slice(2, 4)] : undefined}
              check={review.inCheck()}
              dests={review.dests()}
              {arrows}
              marks={squareMarks}
              badge={mr && node.uci && !overview ? { square: node.uci.slice(2, 4), cls: mr.class as MoveClass } : null}
              onmove={(orig, dest, promotion) => review.play(orig, dest, promotion)}
            />
          </div>
        {/if}
        {@render playerBar(bottom)}
      </div>
    {/if}
  </div>

  <aside class="panel rv-panel" aria-label={m.review.panel}>
    <header class="rv-head">
      <div class="rv-topline">
        <button class="btn sm ghost icon-sm" title={m.review.backTitle} aria-label={m.review.back} onclick={back}>
          <ChevronLeft size={18} strokeWidth={2} aria-hidden="true" />
        </button>
        {#if g}
          <p class="rv-name">
            <span class="opp" title={opponent()}>{fmt(m.review.vs, { name: opponent() })}</span>
            {#if opponentRating()}<span class="dim num">({opponentRating()})</span>{/if}
            <span class="rv-date" title={playedDate(g.played_at, g.date_precision)}>{headDate}</span>
          </p>
        {/if}
      </div>
      {#if g}
        <!-- Structure instead of separators: the categories as chips, the opening on its own line. -->
        <div class="rv-chips">
          {#if g.outcome}
            <span class="cat {g.outcome}"><b>{g.result}</b>{m.games.outcomes[g.outcome]}</span>
          {:else}
            <span class="cat"><b>{g.result}</b></span>
          {/if}
          {#if g.time_class || g.time_control}
            <span class="cat">{#if g.time_class}<span class="k">{m.games.timeClasses[g.time_class]}</span>{/if}{timeControl(g)}</span>
          {/if}
          {#if g.vs_computer}<span class="cat">{m.games.vsComputer}</span>{/if}
          <span class="cat"><GameMarks kind="source" row={g} /><span class="src-name">{m.games.sourceShort[g.source]}</span></span>
          {#if g.opening_name}<span class="rv-opening" title={g.opening_name}>{g.opening_name}</span>{/if}
        </div>
      {/if}
      <div class="rv-tabline">
        <div class="tabs" role="tablist" aria-label={m.review.tabs}>
          <button role="tab" aria-selected={review.tab === "review"} onclick={() => (review.tab = "review")}>{m.review.tabReview}</button>
          <button role="tab" aria-selected={review.tab === "analysis"} title={m.review.tabAnalysisTitle} disabled={drill} onclick={() => (review.tab = "analysis")}>{m.review.tabAnalysis}</button>
        </div>
        <div class="rv-tools">
          <button class="btn sm ghost icon-sm" title={m.review.flip} aria-label={m.review.flip} onclick={() => review.flip()}>
            <ArrowDownUp size={18} strokeWidth={1.9} aria-hidden="true" />
          </button>
          <div class="menu-wrap">
            <button class="btn sm ghost icon-sm" title={m.review.more} aria-label={m.review.more} aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
              <Ellipsis size={18} strokeWidth={1.9} aria-hidden="true" />
            </button>
            {#if menuOpen}
              <div class="menu" role="menu">
                {#if site}
                  <button role="menuitem" title={m.game.openTitle} onclick={openOnPlatform}><ExternalLink size={16} strokeWidth={1.9} aria-hidden="true" />{fmt(m.game.openOn, { site })}</button>
                {/if}
                <button role="menuitem" onclick={copyPgn} aria-live="polite">
                  <Copy size={16} strokeWidth={1.9} aria-hidden="true" />{copyState === "copied" ? m.game.copied : copyState === "failed" ? m.game.copyFailed : m.game.copyPgn}
                </button>
              </div>
            {/if}
          </div>
        </div>
      </div>
    </header>

    <div class="panel-body" class:an-body={review.tab === "analysis"} class:mv-body={!drill && review.tab === "review" && review.started} use:scrollEdge>
      {#if drill}
        <PlayOn />
      {:else if review.tab === "analysis"}
        <ReviewAnalysis live={liveWanted} ontoggle={toggleLive} />
      {:else if review.started}
        <ReviewMove />
      {:else}
        <ReviewOverview />
      {/if}
    </div>

    {#if drill}
      <footer class="rv-foot tr-foot">
        {#if playOn.phase === "done" || playOn.phase === "error"}
          <button class="btn" onclick={() => playOn.again()}><RotateCcw size={22} strokeWidth={2} aria-hidden="true" />{m.review.playOn.retry}</button>
          <button class="btn primary" onclick={() => playOn.toGame()}>{m.review.backToGame} <span class="kbd">Esc</span></button>
        {:else}
          <button class="btn" title={m.review.playOn.hintTitle} disabled={playOn.phase !== "yours"} onclick={() => playOn.hint()}><Lightbulb size={22} strokeWidth={2} aria-hidden="true" />{m.review.playOn.hint} <span class="kbd">H</span></button>
          <button class="btn" title={m.review.playOn.stopTitle} onclick={() => playOn.stop()}>{m.review.playOn.stop} <span class="kbd">Esc</span></button>
        {/if}
      </footer>
    {:else if overview}
      <footer class="rv-foot">
        <button class="btn primary" disabled={!result} onclick={() => review.startReview()}>{m.review.startReview} <span class="kbd">Enter</span></button>
        {#if !result}<span class="foot-note">{engine.missing ? m.review.startReviewNoEngine : m.review.startReviewLater}</span>{/if}
      </footer>
    {:else}
      <footer class="rv-foot steps">
        <button class="btn" title={m.review.prev} disabled={!review.hasPrev()} onclick={() => review.prev()}>
          <ChevronLeft size={22} strokeWidth={2} aria-hidden="true" />{m.review.stepBack}
        </button>
        <button class="btn" title={m.review.next} disabled={!review.hasNext()} onclick={() => review.next()}>
          {m.review.stepNext}<ChevronRight size={22} strokeWidth={2} aria-hidden="true" />
        </button>
        {#if result && !review.hasNextMistake()}
          <!-- No mistake left: the way on is the summary, not a dead button. -->
          <button class="btn" onclick={() => review.toSummary()}>{m.review.summary}</button>
        {:else}
          <button class="btn" class:primary={(review.tab === "analysis" || !review.askBest()) && (!variation || !!review.line)} title={m.review.nextMistakeTitle} disabled={!result} onclick={() => review.nextMistake()}>
            {m.review.nextMistake} <span class="kbd">N</span>
          </button>
        {/if}
      </footer>
    {/if}
  </aside>
</section>

<style>
  .stage .status-error {
    max-width: 40ch;
  }
</style>
