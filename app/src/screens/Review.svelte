<script lang="ts">
  // Review of one game: board with eval bar and player bars; the panel has a
  // head (back, metadata in one line, tabs Review / Analysis, flip, a small menu), a body (the
  // summary, then move by move after "Start review", or the Analysis tab) and a foot with the
  // large buttons (Start review, or Back / Next / Next mistake).
  import { onMount, untrack } from "svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Copy from "@lucide/svelte/icons/copy";
  import Board, { type Arrow, type SquareMark } from "../components/Board.svelte";
  import EvalBar from "../components/EvalBar.svelte";
  import GameMarks from "../components/GameMarks.svelte";
  import ReviewAnalysis from "../components/ReviewAnalysis.svelte";
  import ReviewMove from "../components/ReviewMove.svelte";
  import ReviewOverview from "../components/ReviewOverview.svelte";
  import { analysis } from "../lib/analysis.svelte";
  import { engine } from "../lib/engine.svelte";
  import { app } from "../lib/app.svelte";
  import { HIGHLIGHTS, PROBLEMS, type MoveClass } from "../lib/board/badges";
  import { moveMarks } from "../lib/explain";
  import { dayDate, playedDate, timeControl } from "../lib/format";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type Side } from "../lib/ipc";
  import { review, type Node } from "../lib/review.svelte";
  import { soundFor, sounds } from "../lib/sound";
  import { scrollEdge } from "../lib/scrollEdge";

  let { id }: { id: number } = $props();

  $effect(() => {
    const gameId = id;
    untrack(() => {
      void review.open(gameId, app.reviewPly);
      app.reviewPly = null;
    });
  });

  const g = $derived(review.detail?.game ?? null);
  const node = $derived(review.current);
  const site = $derived(g && g.source !== "pgn" && g.url ? m.sites[g.source] : null);
  const clocks = $derived(node ? review.clocks() : { white: null, black: null });
  const live = $derived(review.engineOn ? review.lines[0] : undefined);
  const result = $derived(review.analysis?.review ?? null);
  const mr = $derived(review.moveReview(node));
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
      if (!n?.san || !before.node || before.root !== root || before.node === n) return;
      sounds.step(soundFor(n.san, n.main && !n.children.some((c) => c.main)));
    });
  });
  // Retry: whether the move tried is good enough.
  let judged: unknown = null;
  $effect(() => {
    const r = review.retry?.result;
    if (r && r !== judged) untrack(() => sounds.play(r.accepted ? "correct" : "wrong"));
    judged = r ?? null;
  });

  let menuOpen = $state(false);
  let copyState = $state<"idle" | "copied" | "failed">("idle");

  const evalShown = $derived(live?.score ?? review.evalAt(node));

  const arrows = $derived.by((): Arrow[] => {
    // During a retry nothing gives the answer away.
    if (review.retry) return [];
    if (review.tab === "analysis") {
      if (!review.engineOn) return [];
      return review.lines
        .filter((l) => l.pv.length > 0)
        .map((l, i) => ({ orig: l.pv[0].slice(0, 2), dest: l.pv[0].slice(2, 4), kind: i === 0 ? "engine" : "engine-alt" }));
    }
    // Review mode, a mistake: the better move (green) and the opponent's best reply (red).
    if (overview || !mr || !node || !PROBLEMS.includes(mr.class as MoveClass)) return [];
    const out: Arrow[] = [];
    if (mr.best_uci) out.push({ orig: mr.best_uci.slice(0, 2), dest: mr.best_uci.slice(2, 4), kind: "better" });
    const reply = review.analysis?.lines[node.ply]?.[0]?.pv[0];
    if (reply) out.push({ orig: reply.slice(0, 2), dest: reply.slice(2, 4), kind: "threat" });
    return out;
  });

  /** Squares the explanation of the current move names (on the move itself only). */
  const squareMarks = $derived.by((): SquareMark[] => {
    if (review.retry || review.tab !== "review" || overview || !mr || !node) return [];
    if (![...PROBLEMS, ...HIGHLIGHTS].includes(mr.class as MoveClass)) return [];
    const marks = moveMarks(review.facts(node));
    if (!marks) return [];
    const out: SquareMark[] = [];
    if (marks.target) out.push({ square: marks.target, kind: "target", tone: marks.tone });
    if (marks.by && marks.by !== marks.target) out.push({ square: marks.by, kind: "by", tone: marks.tone });
    return out;
  });

  /** The header's date: the day (the time of day in its tooltip), or as exact as it is known. */
  const headDate = $derived(g ? (g.date_precision === "day" || g.date_precision === "time" ? dayDate(g.played_at) : playedDate(g.played_at, g.date_precision)) : "");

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
    review.close();
    app.closeReview();
  }

  function toggleLive() {
    liveWanted = !liveWanted;
    review.tab = "analysis";
  }

  /** Esc: closes the menu, ends a retry, a better line or a variation, else back to the list. */
  function escape() {
    if (menuOpen) menuOpen = false;
    else if (review.retry) review.endRetry();
    else if (review.factLine && review.onFactLine()) review.go(review.factLine.mistake);
    else if (review.betterFor && !node?.main) review.go(review.betterFor);
    else if (node && !node.main) review.backToMainline();
    else back();
  }

  onMount(() => {
    review.startEvents();
    analysis.start();
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      const keys: Record<string, () => void> = {
        ArrowLeft: () => review.prev(),
        ArrowRight: () => (overview ? review.startReview() : review.next()),
        Home: () => review.first(),
        End: () => review.last(),
        f: () => review.flip(),
        e: toggleLive,
        t: () => (review.tab = review.tab === "analysis" ? "review" : "analysis"),
        n: () => review.nextMistake(),
        b: () => review.showBetterLine(),
        r: () => review.startRetry(),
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
        <div class="board-row">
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
          {#if g.time_class || timeControl(g)}
            <span class="cat">{#if g.time_class}<span class="k">{m.games.timeClasses[g.time_class]}</span>{/if}{timeControl(g)}</span>
          {/if}
          {#if g.vs_computer}<span class="cat">{m.games.vsComputer}</span>{/if}
          <span class="cat"><GameMarks kind="source" row={g} />{m.games.sourceShort[g.source]}</span>
        </div>
        {#if g.opening_name}<p class="rv-opening">{g.opening_name}</p>{/if}
      {/if}
      <div class="rv-tabline">
        <div class="tabs" role="tablist" aria-label={m.review.tabs}>
          <button role="tab" aria-selected={review.tab === "review"} onclick={() => (review.tab = "review")}>{m.review.tabReview}</button>
          <button role="tab" aria-selected={review.tab === "analysis"} title={m.review.tabAnalysisTitle} onclick={() => (review.tab = "analysis")}>{m.review.tabAnalysis}</button>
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

    <div class="panel-body" class:an-body={review.tab === "analysis"} use:scrollEdge>
      {#if review.tab === "analysis"}
        <ReviewAnalysis live={liveWanted} ontoggle={toggleLive} />
      {:else if review.started}
        <ReviewMove />
      {:else}
        <ReviewOverview />
      {/if}
    </div>

    {#if overview}
      <footer class="rv-foot">
        <button class="btn primary" disabled={!result} onclick={() => review.startReview()}>{m.review.startReview} <span class="kbd">Enter</span></button>
        {#if !result}<span class="foot-note">{engine.missing ? m.review.startReviewNoEngine : m.review.startReviewLater}</span>{/if}
      </footer>
    {:else}
      <footer class="rv-foot steps">
        <button class="btn" title={m.review.prev} disabled={!node?.parent} onclick={() => review.prev()}>
          <ChevronLeft size={22} strokeWidth={2} aria-hidden="true" />{m.review.stepBack}
        </button>
        <button class="btn" title={m.review.next} disabled={!node?.children.length} onclick={() => review.next()}>
          {m.review.stepNext}<ChevronRight size={22} strokeWidth={2} aria-hidden="true" />
        </button>
        <button class="btn primary" title={m.review.nextMistakeTitle} disabled={!result || !review.hasNextMistake()} onclick={() => review.nextMistake()}>
          {m.review.nextMistake} <span class="kbd">N</span>
        </button>
      </footer>
    {/if}
  </aside>
</section>

<style>
  .stage .status-error {
    max-width: 40ch;
  }
</style>
