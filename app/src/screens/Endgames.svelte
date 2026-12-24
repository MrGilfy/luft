<script lang="ts">
  // Endgame practice, the second category of the Puzzles screen: the board in the middle,
  // seen from your side; the panel head has the switch, the topics and your progress, the body
  // the goal, your moves against the limit, the feedback and, after the drill, what to aim for
  // and the drills of the topic; the foot Hint / Show solution / Next as in Puzzles. What the
  // tables say shows only after a mistake and at the end. Never next to the
  // Play view: it lives on the Puzzles screen only.
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import Lightbulb from "@lucide/svelte/icons/lightbulb";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import X from "@lucide/svelte/icons/x";
  import Board, { type Arrow, type SquareMark } from "../components/Board.svelte";
  import EndgameTables from "../components/EndgameTables.svelte";
  import PuzzleCategory from "../components/PuzzleCategory.svelte";
  import { app } from "../lib/app.svelte";
  import { endgames, isDue, lastPiece, topicCounts } from "../lib/endgames.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { DrillInfo } from "../lib/ipc";
  import { moveLabelAt, sanLine } from "../lib/puzzles.svelte";
  import { scrollEdge } from "../lib/scrollEdge";
  import Choice from "../components/Choice.svelte";

  const t = m.endgames;

  onMount(() => {
    void endgames.load();
    const offTables = endgames.watchTables();
    const offScan = endgames.watchScan();
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      const keys: Record<string, () => void> = {
        h: () => void endgames.hintNext(),
        s: () => void endgames.showSolution(),
        " ": () => void endgames.next(),
        Enter: () => {
          if (endgames.finished) void endgames.next();
        },
      };
      const action = keys[e.key];
      if (!action) return;
      if ((e.key === "Enter" || e.key === " ") && e.target instanceof HTMLButtonElement) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      offTables();
      offScan();
    };
  });

  const d = $derived(endgames.current);
  const start = $derived(endgames.start);
  const user = $derived(endgames.user());
  const finished = $derived(endgames.finished);
  const playing = $derived(endgames.status === "playing" || endgames.status === "thinking");
  const target = $derived(endgames.target());
  /** Your move in a position from your games, numbered: "52. Rg8". */
  const ownMove = (x: DrillInfo) => {
    const at = moveLabelAt(x.fen);
    return `${at.number}${at.black ? "…" : "."} ${x.game?.played ?? ""}`;
  };
  type DrillText = { topic?: string; name: string; aim: string };
  /** A drill's name with its topic, set small above it (structure instead of "·"): "Rook v pawn"
   *  over "Cut off along the rank"; a position from your games: "Against quietrook" over "52. Rg8". */
  const name = (x: DrillInfo): { topic: string | null; name: string } => {
    if (x.game) return { topic: fmt(x.game.vs_computer ? t.yours.topicComputer : t.yours.topic, { opponent: x.game.opponent }), name: ownMove(x) };
    const text = (t.drill as Record<string, DrillText>)[x.id];
    return { topic: text?.topic ?? null, name: text?.name ?? x.id };
  };
  const current = $derived(d ? name(d) : null);
  const aim = $derived(d && !d.game ? ((t.drill as Record<string, DrillText>)[d.id]?.aim ?? null) : null);
  /** Your positions: what your move did in the game. */
  const fromGame = $derived.by(() => {
    const g = d?.game;
    if (!d || !g) return null;
    const before = d.goal === "draw" ? "draw" : "win";
    const key = g.after && g.after !== before ? (`${before}-${g.after}` as keyof typeof t.yours.played) : "unknown";
    return fmt(t.yours.played[key] ?? t.yours.played.unknown, { move: ownMove(d) });
  });

  /** How the scan of your games went, for the Yours topic. */
  const scanLines = $derived.by((): string[] => {
    const sc = endgames.scan;
    const own = endgames.drills.filter((x) => x.game);
    const out: string[] = [];
    if (sc?.phase === "scanning") out.push(fmt(t.yours.scanning, { done: sc.games_done, total: sc.games_total }));
    else if (sc?.phase === "paused") out.push(t.yours.paused);
    else if (sc?.phase === "failed") out.push(fmt(t.yours.failed, { error: sc.error ?? "" }));
    if (own.length === 1) out.push(t.yours.foundOne);
    else if (own.length) out.push(fmt(t.yours.found, { n: own.length, games: new Set(own.map((x) => x.game!.id)).size }));
    if (sc && sc.phase !== "scanning" && sc.uncovered.small) out.push(fmt(t.yours.small, { n: sc.uncovered.small }));
    if (sc && sc.phase !== "scanning" && sc.uncovered.large) out.push(fmt(t.yours.large, { n: sc.uncovered.large }));
    return out;
  });
  const yours = $derived(endgames.topic === "yours");

  const counts = $derived(topicCounts(endgames.drills, endgames.topic, Date.now()));
  /** The chapters as one choice row; a chapter's due drills as a small number beside its name. */
  const topicOptions = $derived(
    endgames.topics.map((tp) => {
      const due = topicCounts(endgames.drills, tp, Date.now()).due;
      return { value: tp, label: t.topicsShort[tp], title: due ? fmt(t.topicDue, { topic: t.topics[tp], n: due }) : t.topics[tp] };
    }),
  );
  /** The goal shows per drill only where a topic mixes goals. */
  const mixedGoals = $derived(new Set(endgames.list.map((x) => x.goal)).size > 1);

  const marks = $derived.by((): SquareMark[] => {
    const sq = endgames.hintSquare();
    return sq ? [{ square: sq, kind: "target", tone: "won" }] : [];
  });
  const arrows = $derived.by((): Arrow[] => {
    const hinted = endgames.hintMove();
    if (hinted) return [{ orig: hinted[0], dest: hinted[1], kind: "better" }];
    // After a mistake, once it is taken back: a move that keeps the result.
    const better = endgames.mistake?.better;
    if (better && !endgames.wrongFen && endgames.status === "playing") return [{ orig: better.slice(0, 2), dest: better.slice(2, 4), kind: "better" }];
    return [];
  });

  const goalText = $derived.by(() => {
    if (!start) return "";
    const args = { limit: start.limit ?? 0, hold: start.hold };
    // A win is a promotion when you have a pawn, else winning their piece, named where it
    // stands now.
    if (start.goal !== "win" || hasPawn(endgames.fen, start.user)) return fmt(t.goals[start.goal], args);
    const last = lastPiece(endgames.fen, start.user);
    if (!last) return fmt(t.goals.winAll, args);
    return fmt(t.goals.winPiece, { ...args, piece: m.board.piecesLower[last.role as keyof typeof m.board.piecesLower], square: last.square });
  });

  const hintText = $derived.by(() => {
    const promo = endgames.hintPromotion() as keyof typeof m.board.piecesLower | null;
    if (promo) return fmt(m.puzzles.hintPromote, { piece: m.board.piecesLower[promo] });
    return endgames.hintMove() ? m.puzzles.hintMove : endgames.hintSquare() ? m.puzzles.hintPiece : null;
  });

  /** The line under the task: a mistake while playing, the result at the end. */
  const feedback = $derived.by((): { text: string; tone: "ok" | "bad" | null } => {
    if (endgames.moveError) return { text: fmt(m.puzzles.checkError, { error: endgames.moveError }), tone: "bad" };
    if (finished && endgames.result) return { text: m.puzzles.results[endgames.result], tone: endgames.result === "failed" ? "bad" : "ok" };
    const mk = endgames.mistake;
    if (mk) return { text: fmt(t.mistake[mk.key], { move: mk.san }), tone: "bad" };
    return { text: "", tone: null };
  });

  /** How it ended, in moves against the tables' line. */
  const endNote = $derived.by((): string[] => {
    const r = endgames.reason;
    if (!finished || !r) return [];
    const n = endgames.userMoves;
    switch (r) {
      case "too_slow":
        return [fmt(t.tooSlow, { limit: start?.limit ?? n })];
      case "shown":
        return [t.shown];
      case "ended":
        return [t.ended];
      case "dead_draw":
        return [t.reached.dead_draw];
      case "held":
        return [fmt(t.reached.held, { n })];
      default: {
        const opt = start?.optimum ?? null;
        const out = [fmt(t.reached[r], { n })];
        if (opt !== null) out.push(n <= opt ? t.bestSame : fmt(t.best, { n: opt }));
        return out;
      }
    }
  });
  const newBest = $derived(
    finished && endgames.result !== "failed" && start?.goal !== "draw" && !d?.random && (endgames.bestBefore === null || endgames.userMoves < endgames.bestBefore) && endgames.reason !== "dead_draw",
  );
  const dueAt = $derived(finished ? (endgames.progress?.due_at ?? null) : null);
  const line = $derived(start && endgames.moves.length ? sanLine(start.fen, endgames.moves) : "");

  /** Whether a side has a pawn in a FEN. */
  function hasPawn(fen: string, side: "white" | "black"): boolean {
    return fen.split(" ")[0].includes(side === "white" ? "P" : "p");
  }

  /** "later today", "tomorrow", "in 3 days": calendar days from today. */
  function when(at: number): string {
    const day = (x: number) => {
      const dt = new Date(x);
      return Date.UTC(dt.getFullYear(), dt.getMonth(), dt.getDate()) / 86_400_000;
    };
    const n = day(at) - day(Date.now());
    return n <= 0 ? m.puzzles.whenToday : n === 1 ? m.puzzles.whenTomorrow : fmt(m.puzzles.whenDays, { n });
  }

  function tag(x: DrillInfo): string | null {
    if (isDue(x, Date.now())) return t.dueTag;
    return null;
  }
</script>

{#snippet resultIcon(result: string)}
  {#if result === "solved"}<Check size={16} strokeWidth={2.6} aria-hidden="true" />{:else if result === "mistake"}<Undo2 size={15} strokeWidth={2.2} aria-hidden="true" />{:else if result === "hint"}<Lightbulb size={15} strokeWidth={2.2} aria-hidden="true" />{:else}<X size={16} strokeWidth={2.6} aria-hidden="true" />{/if}
{/snippet}

<section class="screen pz" aria-label={m.puzzles.category.endgames}>
  <div class="stage">
    {#if endgames.error}
      <p class="status-error" role="alert">{fmt(t.loadError, { error: endgames.error })}</p>
    {:else if !endgames.tables || !endgames.loaded}
      <p class="meta">{t.loading}</p>
    {:else if !endgames.packReady}
      <div class="pz-empty">
        <h2>{t.setupTitle}</h2>
        <p>{t.setupBody}</p>
        <EndgameTables view="pack" />
        <p class="meta">{t.setupOwn} <button class="link-btn" onclick={() => app.showSettings("endgames")}>{m.puzzles.runs.openSettings}</button></p>
      </div>
    {:else if d}
      <div class="board-col">
        <div class="board-row no-eval">
          <Board
            fen={endgames.boardFen()}
            orientation={user}
            turn={endgames.turn()}
            lastMove={endgames.lastMove()}
            check={endgames.inCheck()}
            dests={endgames.dests()}
            {arrows}
            {marks}
            onmove={(orig, dest, promotion) => void endgames.play(orig, dest, promotion)}
          />
        </div>
      </div>
    {:else if endgames.topic === "yours"}
      <div class="page-empty"><p>{endgames.list.length ? t.noneReady : t.yours.none}</p></div>
    {:else}
      <p class="meta">{t.noneReady}</p>
    {/if}
  </div>

  <aside class="panel rv-panel pz-panel" aria-label={t.panel}>
    <header class="panel-head pz-head">
      <div class="pz-title"><PuzzleCategory /></div>
      {#if endgames.topics.length > 1}
        <Choice label={t.topicLabel} options={topicOptions} value={endgames.topic} onchange={(tp) => endgames.setTopic(tp)}>
          {#snippet item(o)}
            {@const due = topicCounts(endgames.drills, o.value, Date.now()).due}
            {o.label}{#if due}<span class="eg-due num" aria-hidden="true">{due}</span>{/if}
          {/snippet}
        </Choice>
      {/if}
      {#if counts.n}
        <!-- The topic, then its counts as number and word, set apart by space. -->
        <p class="pz-count kvs">
          <span class="count"><b class="num">{counts.solved}</b>{fmt(t.solvedOf, { n: counts.n })}</span>
          {#if counts.due}<span class="count"><b class="num">{counts.due}</b>{t.due}</span>{/if}
        </p>
      {/if}
    </header>

    <div class="panel-body" use:scrollEdge>
      {#if endgames.tables && endgames.loaded && !endgames.packReady}
        <!-- Not an empty panel while the tables are missing: what comes here, and from where. -->
        <div class="section"><p class="pz-from">{t.panelWaiting}</p></div>
      {/if}
      {#if d && endgames.packReady}
        <div class="section">
          <div class="eg-name">{#if current?.topic}<span class="over" title={current.topic}>{current.topic}</span>{/if}<span class="t">{current?.name}</span></div>
          {#if finished}
            <div class="prompt pz-result {feedback.tone ?? ''}" aria-live="polite">{#if feedback.tone === "ok"}<Check size={26} strokeWidth={2.6} aria-hidden="true" />{:else}<X size={26} strokeWidth={2.6} aria-hidden="true" />{/if}{feedback.text}</div>
          {:else}
            <div class="prompt">{m.puzzles.toMove[user]}</div>
            <div class="prompt-sub">{goalText}</div>
          {/if}
          {#if start && target}
            <div class="pz-run eg-count" aria-live="off">
              <div class="pz-run-stat">
                <span class="label">{start.goal === "draw" ? t.movesHeld : t.yourMoves}</span>
                <span class="pz-score num">{endgames.userMoves} <span class="eg-of">{fmt(t.limitOf, { n: target })}</span></span>
              </div>
            </div>
          {/if}
          {#if hintText && !finished}<p class="pz-hint"><Lightbulb size={16} strokeWidth={2} aria-hidden="true" />{hintText}</p>{/if}
          {#if !finished}
          <p class="pz-feedback {feedback.tone ?? ''}" aria-live="polite">
            {#if feedback.tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if feedback.tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}
            {feedback.text}
          </p>
          {/if}
          {#if endgames.mistake && !finished}
            {@const promo = endgames.mistake.better && endgames.mistake.better.length > 4 ? (endgames.mistake.better[4] as keyof typeof m.board.piecesLower) : null}
            <p class="pz-due">{promo ? fmt(t.tryAgainPromote, { piece: m.board.piecesLower[promo] }) : t.tryAgain}</p>
          {/if}
          {#each endNote as note (note)}<p class="pz-due">{note}</p>{/each}
          {#if newBest && endgames.bestBefore !== null}<p class="pz-due"><b class="pz-new-best">{fmt(t.newBest, { n: endgames.userMoves })}</b></p>{/if}
          {#if dueAt}<p class="pz-due">{fmt(m.puzzles.dueAgain, { when: when(dueAt) })}</p>{/if}
        </div>

        {#if finished}
          <div class="section pz-after">
            {#if line}
              <div class="label">{t.moves}</div>
              <p class="pz-line san eg-line">{line}</p>
            {/if}
            {#if aim}
              <div class="label">{t.about}</div>
              <p class="pz-from eg-aim">{aim}</p>
            {/if}
            {#if d?.game && fromGame}
              {@const g = d.game}
              <div class="label">{t.yours.label}</div>
              <p class="pz-from eg-aim">{fromGame}</p>
              <button class="btn sm" title={t.yours.openGameTitle} onclick={() => app.openReview(g.id, g.ply)}>{t.yours.openGame}</button>
            {/if}
          </div>
        {/if}
      {/if}

      {#if endgames.packReady && yours}
        <div class="section" aria-live="polite">
          {#each scanLines as text (text)}<p class="pz-due">{text}</p>{/each}
          {#if endgames.scan && endgames.scan.phase !== "scanning" && (endgames.scan.uncovered.small || endgames.scan.uncovered.large)}
            <button class="link-btn" onclick={() => app.showSettings("endgames")}>{m.puzzles.runs.openSettings}</button>
          {/if}
        </div>
      {/if}

      {#if endgames.packReady && endgames.list.length}
        <div class="section">
          <div class="label">{t.drills}</div>
          <ul class="eg-drills">
            {#each endgames.list as x, i (x.id)}
              {@const cur = d?.id === x.id}
              {@const label = x.progress.last_result ? m.puzzles.results[x.progress.last_result] : null}
              {@const title = name(x)}
              <!-- The topic once, over its group of drills. -->
              {#if title.topic && (i === 0 || name(endgames.list[i - 1]).topic !== title.topic)}
                <li class="eg-group" aria-hidden="true">{title.topic}</li>
              {/if}
              <li>
                <button
                  aria-current={cur ? "true" : undefined}
                  disabled={!x.ready}
                  title={cur ? t.restartTitle : undefined}
                  onclick={() => void endgames.open(x.id)}
                >
                  <span class="eg-res {x.progress.last_result ?? 'none'}" title={label ?? undefined}>
                    {#if x.progress.last_result}{@render resultIcon(x.progress.last_result)}<span class="visually-hidden">{label}</span>{/if}
                  </span>
                  <span class="eg-drill-name">{title.name}{#if title.topic}<span class="visually-hidden">, {title.topic}</span>{/if}</span>
                  <span class="eg-drill-meta">
                    {#if cur && !finished}<RotateCcw size={14} strokeWidth={2.2} aria-label={t.restart} />{/if}
                    {#if tag(x)}<span class="eg-tag">{tag(x)}</span>{/if}
                    {#if x.progress.best_moves !== null && x.goal !== "draw" && !x.random}<span class="num">{fmt(t.yourBest, { n: x.progress.best_moves })}</span>{/if}
                    {#if mixedGoals}<span class="eg-goal">{t.goalTags[x.goal]}</span>{/if}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>

    {#if endgames.packReady && endgames.list.length}
    <footer class="rv-foot pz-foot">
      {#if !finished}
      <button class="btn" title={endgames.hint === 0 ? t.hintPieceTitle : t.hintMoveTitle} disabled={!playing || endgames.hint >= 2} onclick={() => void endgames.hintNext()}>
        <Lightbulb size={20} strokeWidth={2} aria-hidden="true" />{m.puzzles.hint} <span class="kbd">H</span>
      </button>
      <button class="btn" title={t.showSolutionTitle} disabled={!playing} onclick={() => void endgames.showSolution()}>{m.puzzles.showSolution} <span class="kbd">S</span></button>
      {/if}
      <button class="btn" class:primary={finished} disabled={!endgames.packReady || !endgames.list.length} onclick={() => void endgames.next()}>{finished ? m.puzzles.nextExercise : m.puzzles.skip} <span class="kbd">Space</span></button>
    </footer>
    {/if}
  </aside>
</section>
