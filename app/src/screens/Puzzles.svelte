<script lang="ts">
  // Puzzles: the board in the middle, seen from the side to move; the
  // panel has the sources (your games, Lichess; both by default), difficulty, your puzzle rating
  // and the filters in its head, the task and what happened in its body, and Hint / Show
  // solution / Next in its foot (the Review's step foot). Game, themes and the reason stay
  // hidden until the puzzle is solved or its solution shown. A mode switch on top; runs
  // (against the clock, Three lives) and theme sets take the head, a finished run's puzzles can
  // be played again from its strip, and the last runs or sets show before and after. The
  // panel's title is the switch Puzzles | Endgames; Endgames takes the whole screen.
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import Heart from "@lucide/svelte/icons/heart";
  import Lightbulb from "@lucide/svelte/icons/lightbulb";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import X from "@lucide/svelte/icons/x";
  import Board, { type Arrow, type SquareMark } from "../components/Board.svelte";
  import SideSquare from "../components/SideSquare.svelte";
  import EngineMissing from "../components/EngineMissing.svelte";
  import LichessDb from "../components/LichessDb.svelte";
  import { engine } from "../lib/engine.svelte";
  import PuzzleCategory from "../components/PuzzleCategory.svelte";
  import Endgames from "./Endgames.svelte";
  import Spark from "../components/insights/Spark.svelte";
  import { app } from "../lib/app.svelte";
  import { shortDate } from "../lib/format";
  import { sentences } from "../lib/explain";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type RunSummary } from "../lib/ipc";
  import { groupThemes, moveLabelAt, puzzleReason, puzzles, sanLine, sideOf, themeName as nameOf, type Color, type Difficulty, type Kind, type Mode, MODES, type Phase, type Source } from "../lib/puzzles.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  /** A newer Lichess puzzle database is offered (checked at most every 30 days). */
  let dbUpdate = $state(false);

  onMount(() => {
    void puzzles.load();
    void ipc.lichessDbCheck(false);
    void ipc.lichessDbStatus().then((s) => (dbUpdate = !!s?.update));
    const offDb = ipc.onLichessDbStatus((s) => {
      dbUpdate = !!s.update;
      // Downloaded from the empty screen: show the new puzzles at once.
      if (s.installed && !puzzles.lichessReady) void puzzles.load();
    });
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      // Endgames has its own keys.
      if (puzzles.category === "endgames") return;
      const practice: Record<string, () => void> = {
        h: () => puzzles.hintNext(),
        s: () => puzzles.showSolution(),
        " ": () => void puzzles.next(),
        Enter: () => {
          if (puzzles.finished) void puzzles.next();
        },
      };
      const keys: Record<string, () => void> =
        puzzles.mode === "practice"
          ? practice
          : puzzles.inSet
            ? { ...practice, Escape: () => void puzzles.endRun() }
            : puzzles.running
              ? { Escape: () => void puzzles.endRun() }
              : puzzles.replaying
                ? { h: practice.h, s: practice.s, Escape: () => puzzles.endReplay() }
                : { Enter: () => void puzzles.startRun() };
      const action = keys[e.key];
      if (!action) return;
      if ((e.key === "Enter" || e.key === " ") && e.target instanceof HTMLButtonElement) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      void offDb.then((f) => f());
    };
  });

  const p = $derived(puzzles.current);
  const solver = $derived<Color>(p ? sideOf(p.fen) : "white");
  const finished = $derived(puzzles.status === "solved" || puzzles.status === "failed");
  const kinds: Kind[] = ["win", "hold"];
  const colors: Color[] = ["white", "black"];
  const phases: Phase[] = ["opening", "middlegame", "endgame"];
  const sourceList: Source[] = ["game", "lichess"];
  const difficulties: Difficulty[] = [-1, 0, 1];
  const difficultyName: Record<Difficulty, string> = { [-1]: m.puzzles.easier, 0: m.puzzles.normal, 1: m.puzzles.harder };
  /** Lichess can be turned on once downloaded (or with Lichess puzzles already in your set). */
  const lichessAvailable = $derived(puzzles.lichessReady || puzzles.all.some((x) => x.source === "lichess"));
  const ratingText = $derived(puzzles.rating ? `${puzzles.rating.rating}${puzzles.rating.provisional ? "?" : ""}` : null);

  const marks = $derived.by((): SquareMark[] => {
    const sq = puzzles.hintSquare();
    return sq ? [{ square: sq, kind: "target", tone: "won" }] : [];
  });
  const arrows = $derived.by((): Arrow[] => {
    // Hint 2: the move asked for.
    const hinted = puzzles.hintMove();
    if (hinted) return [{ orig: hinted[0], dest: hinted[1], kind: "better" }];
    // After the solution is shown: its first move.
    if (!p || puzzles.status !== "failed") return [];
    const first = p.solution[0];
    return puzzles.played.length <= 1 ? [{ orig: first.slice(0, 2), dest: first.slice(2, 4), kind: "better" }] : [];
  });

  const task = $derived(!p ? "" : puzzles.played.length > 0 && !finished ? m.puzzles.taskMore : m.puzzles.task[p.kind]);

  /** Hints: first the piece is marked, then the move shown as an arrow. */
  const hintText = $derived.by(() => {
    const promo = puzzles.hintPromotion() as keyof typeof m.board.piecesLower | null;
    if (promo) return fmt(m.puzzles.hintPromote, { piece: m.board.piecesLower[promo] });
    return puzzles.hintMove() ? m.puzzles.hintMove : puzzles.hintSquare() ? m.puzzles.hintPiece : null;
  });

  const feedback = $derived.by((): { text: string; tone: "ok" | "bad" | "wait" | null } => {
    if (!p) return { text: "", tone: null };
    if (puzzles.status === "checking") return { text: m.puzzles.checking, tone: "wait" };
    if (puzzles.checkError) return { text: fmt(m.puzzles.checkError, { error: puzzles.checkError }), tone: "bad" };
    if (puzzles.status === "wrong") return { text: m.puzzles.wrong, tone: "bad" };
    // Finished: one of four results.
    if (finished && puzzles.result) return { text: m.puzzles.results[puzzles.result], tone: puzzles.result === "failed" ? "bad" : "ok" };
    if (puzzles.played.length > 0) return { text: m.puzzles.keepGoing, tone: "ok" };
    return { text: "", tone: null };
  });

  /** After the result: another move that counted, or how the miss came about. */
  const resultNote = $derived.by((): string | null => {
    if (!finished) return null;
    if (puzzles.otherMate) return m.puzzles.anyMate;
    if (puzzles.stronger) return fmt(m.puzzles.alsoGood, { move: puzzles.stronger });
    if (puzzles.status === "failed") return m.puzzles.missedSolution;
    if (puzzles.result === "failed") return m.puzzles.missedArrow;
    return null;
  });

  const why = $derived.by(() => {
    const reason = p ? puzzleReason(p) : null;
    return reason ? (sentences([reason], solver, "great")[0] ?? null) : null;
  });
  const solution = $derived(p ? sanLine(p.fen, p.solution) : "");
  const from = $derived.by(() => {
    const g = p?.game;
    if (!p || !g) return null;
    const at = moveLabelAt(p.fen);
    const move = `${at.number}${at.black ? "…" : "."} ${g.played}`;
    return fmt(g.vs_computer ? m.puzzles.fromGameComputer : m.puzzles.fromGame, { name: g.opponent, played: move });
  });
  const shownThemes = $derived(p ? p.themes.filter((t) => !t.startsWith("mateIn") && !["opening", "middlegame", "endgame"].includes(t)) : []);

  /** "later today", "tomorrow", "in 3 days": calendar days from today. */
  function when(at: number): string {
    const day = (t: number) => {
      const d = new Date(t);
      return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000;
    };
    const n = day(at) - day(Date.now());
    return n <= 0 ? m.puzzles.whenToday : n === 1 ? m.puzzles.whenTomorrow : fmt(m.puzzles.whenDays, { n });
  }

  function themeName(t: string): string {
    return nameOf(t, m.puzzles.themeNames);
  }
  const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

  /** "20 allowed", "14 missed"; a side that never came up is left out. */
  function weakCounts(w: { allowed: number; missed: number }): string[] {
    return [w.allowed ? fmt(m.puzzles.weakAllowed, { n: w.allowed }) : "", w.missed ? fmt(m.puzzles.weakMissed, { n: w.missed }) : ""].filter(Boolean);
  }

  /** The theme filter in groups (motifs, mates, endgames, …). */
  const themeGroups = $derived(groupThemes(puzzles.themes, themeName));

  function toggle<T>(list: T[], value: T): T[] {
    return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
  }

  function openGame() {
    const g = p?.game;
    if (g) app.openReview(g.id, g.ply);
  }

  // Runs.
  const run = $derived(puzzles.run);
  const inRun = $derived(puzzles.mode !== "practice");
  const clockText = (ms: number) => {
    const total = Math.ceil(ms / 1000);
    return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
  };
  const left = $derived(puzzles.left());
  const lives = $derived(run?.info?.lives ?? 3);
  const overReason = $derived.by(() => {
    if (run?.phase !== "over") return null;
    if (run.mistakes >= lives) return m.puzzles.runs.overLives;
    if (left === 0) return m.puzzles.runs.overTime;
    return m.puzzles.runs.overEnded;
  });
  const newBest = $derived(!!run?.saved && run.score > 0 && (run.saved.best_before === null || run.score > run.saved.best_before));
  const hardest = $derived(run ? Math.max(0, ...run.items.filter((i) => i.result === "solved").map((i) => i.rating ?? 0)) : 0);
  /** A mode's name for a tooltip: "Against the clock, 3 minutes". */
  const modeTopic = (mode: Exclude<Mode, "practice">): string | null => (m.puzzles.runs.titleTopics as Record<string, string>)[mode] ?? null;
  const modeTitle = (mode: Mode) => (mode === "practice" ? m.puzzles.runs.modes.practice : [modeTopic(mode), m.puzzles.runs.titles[mode]].filter(Boolean).join(", "));

  // Theme sets, playing a run's puzzle again, the last runs.
  const isSet = $derived(run?.mode === "theme");
  /** A run is on: moves are checked on the screen, no hints, no notes after a puzzle. */
  const checked = $derived(puzzles.running);
  const replaying = $derived(puzzles.replaying);
  /** After a run or set the panel shows its result, unless one of its puzzles is played again. */
  const showPuzzle = $derived(!!p && !(run?.phase === "over" && !replaying));
  const setSize = $derived(run?.info?.size || 10);
  const clean = $derived(run ? run.items.filter((i) => i.result === "solved").length : 0);
  /** The run's heading: its topic small above its name ("Theme set" over "Fork"). */
  const runTitle = $derived(
    run ? (run.mode === "theme" ? { topic: m.puzzles.runs.set.title, name: cap(themeName(run.theme ?? "")) } : { topic: modeTopic(run.mode), name: m.puzzles.runs.titles[run.mode] }) : { topic: null, name: "" },
  );
  const setThemeGroups = $derived(groupThemes(puzzles.setThemes, themeName));
  const recent = $derived(run?.info?.recent ?? []);
  /** Oldest first, for the trend line. */
  const recentScores = $derived(recent.map((r) => r.score).reverse());
  /** A past run: its score, then the rest muted beside it. */
  function rowText(r: RunSummary): [string, string] {
    if (r.mode === "theme") return [fmt(m.puzzles.runs.setRow, { score: r.score, n: r.puzzles }), fmt(m.puzzles.runs.setClean, { n: Math.max(0, r.puzzles - r.mistakes) })];
    return [fmt(m.puzzles.runs.runRow, { score: r.score }), r.mistakes === 1 ? m.puzzles.runs.runMistake : fmt(m.puzzles.runs.runMistakes, { n: r.mistakes })];
  }
</script>

{#snippet level(locked: boolean)}
  <div class="pz-level">
    <div class="seg sm" role="group" aria-label={m.puzzles.difficulty}>
      {#each difficulties as d (d)}
        <button aria-pressed={puzzles.difficulty === d} disabled={locked} onclick={() => puzzles.setDifficulty(d)}>{difficultyName[d]}</button>
      {/each}
    </div>
    {#if ratingText}
      <span class="pz-rating" title={puzzles.rating?.from_lichess ? m.puzzles.ratingFromLichess : m.puzzles.ratingTitle}>
        {m.puzzles.rating} <b class="num">{ratingText}</b>
      </span>
    {/if}
  </div>
{/snippet}

{#snippet resultIcon(result: string)}
  {#if result === "solved"}<Check size={16} strokeWidth={2.6} aria-hidden="true" />{:else if result === "mistake"}<Undo2 size={15} strokeWidth={2.2} aria-hidden="true" />{:else if result === "hint"}<Lightbulb size={15} strokeWidth={2.2} aria-hidden="true" />{:else}<X size={16} strokeWidth={2.6} aria-hidden="true" />{/if}
{/snippet}

{#if puzzles.category === "endgames"}
<Endgames />
{:else}
<section class="screen pz" aria-label={m.puzzles.title}>
  <div class="stage">
    {#if puzzles.error}
      <p class="status-error" role="alert">{fmt(m.puzzles.loadError, { error: puzzles.error })}</p>
    {:else if p}
      <div class="board-col">
        <div class="board-row no-eval">
          <Board
            fen={puzzles.fen()}
            orientation={solver}
            turn={puzzles.turn()}
            lastMove={puzzles.lastMove()}
            check={puzzles.inCheck()}
            dests={puzzles.dests()}
            {arrows}
            {marks}
            onmove={(orig, dest, promotion) => void puzzles.play(orig, dest, promotion)}
          />
        </div>
      </div>
    {:else if inRun && run}
      <div class="pz-empty">
        <h2>{#if runTitle.topic}<span class="over">{runTitle.topic}</span>{/if}{runTitle.name}</h2>
        <p>{isSet ? m.puzzles.runs.rules.theme : run.info?.seconds ? m.puzzles.runs.rules.clock : m.puzzles.runs.rules.lives}</p>
        {#if !isSet}<p class="meta">{m.puzzles.runs.unrated}</p>{/if}
        {#if run.info && !run.info.ready}
          <p>{isSet ? m.puzzles.runs.set.none : m.puzzles.runs.needLichess}</p>
          {#if !puzzles.lichessReady}<div><button class="btn md" onclick={() => app.showSettings("puzzles")}>{m.puzzles.runs.openSettings}</button></div>{/if}
        {:else if run.phase === "starting"}
          <p class="meta">{m.puzzles.runs.starting}</p>
        {/if}
        {#if run.error}<p class="status-error" role="alert">{fmt(m.puzzles.runs.error, { error: run.error })}</p>{/if}
      </div>
    {:else if puzzles.fetching}
      <p class="meta">{m.puzzles.picking}</p>
    {:else if puzzles.loaded}
      <div class="pz-empty">
        {#if puzzles.lichessOn && puzzles.lichessNone}
          <h2>{m.puzzles.doneTitle}</h2>
          <p>{m.puzzles.lichessNoneFiltered}</p>
          <div><button class="btn md" onclick={() => puzzles.setFilters((f) => Object.assign(f, { kinds: [], colors: [], phases: [], theme: "" }))}>{m.puzzles.resetFilters}</button></div>
        {:else if puzzles.all.length === 0}
          <h2>{m.puzzles.none}</h2>
          {#if engine.missing}<EngineMissing lead={m.engine.missing.puzzles} />{:else}<p>{m.puzzles.noneBody}</p>{/if}
          {#if !puzzles.lichessReady}
            <!-- Something to start with right away, as Endgames offers its tables. -->
            <div class="pz-start">
              <h3>{m.puzzles.startLichess}</h3>
              <LichessDb />
            </div>
          {:else if !puzzles.sources.includes("lichess")}
            <div class="pz-start">
              <p>{m.puzzles.useLichessBody}</p>
              <div><button class="btn md" onclick={() => puzzles.toggleSource("lichess")}>{m.puzzles.useLichess}</button></div>
            </div>
          {/if}
        {:else if puzzles.list.length === 0}
          <p>{m.puzzles.noneFiltered}</p>
          <div><button class="btn md" onclick={() => puzzles.setFilters((f) => Object.assign(f, { kinds: [], colors: [], phases: [], theme: "" }))}>{m.puzzles.resetFilters}</button></div>
        {:else if !puzzles.practice}
          <h2>{m.puzzles.doneTitle}</h2>
          <p>{m.puzzles.doneBody}{#if puzzles.nextDue}{" "}{fmt(m.puzzles.nextDue, { when: when(puzzles.nextDue) })}{/if}</p>
          {#if puzzles.counts.later > 0}
            <div><button class="btn md" title={m.puzzles.practiceTitle} onclick={() => puzzles.practiceMore()}>{m.puzzles.practice}</button></div>
          {/if}
        {:else}
          <h2>{m.puzzles.doneTitle}</h2>
          <p>{m.puzzles.allPracticed}</p>
        {/if}
      </div>
    {/if}
  </div>

  <aside class="panel rv-panel pz-panel" aria-label={m.puzzles.panel}>
    <header class="panel-head pz-head">
      <PuzzleCategory />
      <div class="seg sm pz-modes" role="group" aria-label={m.puzzles.runs.modeLabel}>
        {#each MODES as md (md)}
          <button aria-pressed={puzzles.mode === md} title={modeTitle(md)} onclick={() => puzzles.setMode(md)}>{m.puzzles.runs.modes[md]}</button>
        {/each}
      </div>
      {#if !inRun}
        <div class="seg sm" role="group" aria-label={m.puzzles.sources}>
          {#each sourceList as s (s)}
            <button
              aria-pressed={puzzles.sources.includes(s) && (s !== "lichess" || lichessAvailable)}
              disabled={s === "lichess" && !lichessAvailable}
              title={s === "lichess" && !lichessAvailable ? m.puzzles.sourceLichessMissing : undefined}
              onclick={() => puzzles.toggleSource(s)}
            >{s === "game" ? m.puzzles.sourceGames : m.puzzles.sourceLichess}</button>
          {/each}
        </div>
        {#if puzzles.lichessOn}{@render level(false)}{/if}
        {#if puzzles.weakOffered.length}
          <div class="pz-weak" role="group" aria-labelledby="pz-weak-label">
            <span class="label" id="pz-weak-label" title={m.puzzles.weakTitle}>{m.puzzles.weak}</span>
            {#each puzzles.weakOffered as w (w.theme)}
              <button
                class="toggle"
                aria-pressed={puzzles.filters.theme === w.theme}
                title={m.puzzles.weakPick}
                onclick={() => puzzles.setFilters((f) => (f.theme = f.theme === w.theme ? "" : w.theme))}
              >{themeName(w.theme)}</button>
              <span class="pz-weak-n num">{#each weakCounts(w) as part (part)}<span>{part}</span>{/each}</span>
            {/each}
          </div>
        {/if}
        <details class="disclosure pz-filters" open={puzzles.filtered > 0}>
          <summary>{m.puzzles.filters}{#if puzzles.filtered > 0}<span class="count">{puzzles.filtered}</span>{/if}</summary>
          <div class="pz-filter-rows">
            <div class="seg sm" role="group" aria-label={m.puzzles.filters}>
              {#each kinds as k (k)}
                <button aria-pressed={puzzles.filters.kinds.includes(k)} onclick={() => puzzles.setFilters((f) => (f.kinds = toggle(f.kinds, k)))}>{m.puzzles.kinds[k]}</button>
              {/each}
            </div>
            <div class="seg sm" role="group" aria-label={m.puzzles.filters}>
              {#each colors as c (c)}
                <button aria-pressed={puzzles.filters.colors.includes(c)} onclick={() => puzzles.setFilters((f) => (f.colors = toggle(f.colors, c)))}>{m.puzzles.colors[c]}</button>
              {/each}
            </div>
            <div class="seg sm" role="group" aria-label={m.puzzles.filters}>
              {#each phases as ph (ph)}
                <button aria-pressed={puzzles.filters.phases.includes(ph)} onclick={() => puzzles.setFilters((f) => (f.phases = toggle(f.phases, ph)))}>{m.puzzles.phases[ph]}</button>
              {/each}
            </div>
            <label class="pz-theme">
              <span class="label">{m.puzzles.themeLabel}</span>
              <select class="select" value={puzzles.filters.theme} onchange={(e) => puzzles.setFilters((f) => (f.theme = e.currentTarget.value))}>
                <option value="">{m.puzzles.anyTheme}</option>
                {#each themeGroups as g (g.group)}
                  <optgroup label={m.puzzles.themeGroups[g.group]}>
                    {#each g.themes as t (t)}<option value={t}>{themeName(t)}</option>{/each}
                  </optgroup>
                {/each}
              </select>
            </label>
            {#if puzzles.filtered > 0}
              <button class="link-btn" onclick={() => puzzles.setFilters((f) => Object.assign(f, { kinds: [], colors: [], phases: [], theme: "" }))}>{m.puzzles.resetFilters}</button>
            {/if}
          </div>
        </details>
        <p class="pz-count kvs">
          {#each ["due", "fresh", "later"] as const as key (key)}
            <span class="count"><b class="num">{puzzles.counts[key].toLocaleString("en-GB")}</b>{m.puzzles.countWords[key]}</span>
          {/each}
        </p>
        {#if dbUpdate}
          <p class="pz-notice">{m.puzzles.lichessUpdate} <button class="link-btn" onclick={() => app.showSettings("puzzles")}>{m.puzzles.lichessUpdateOpen}</button></p>
        {/if}
      {:else if run && isSet}
        {#if run.phase !== "running"}
          <label class="pz-theme">
            <span class="label">{m.puzzles.runs.set.theme}</span>
            <select class="select" value={puzzles.setTheme} onchange={(e) => puzzles.chooseSetTheme(e.currentTarget.value)}>
              {#if !puzzles.setThemes.includes(puzzles.setTheme)}<option value={puzzles.setTheme}>{themeName(puzzles.setTheme)}</option>{/if}
              {#each setThemeGroups as g (g.group)}
                <optgroup label={m.puzzles.themeGroups[g.group]}>
                  {#each g.themes as t (t)}<option value={t}>{themeName(t)}</option>{/each}
                </optgroup>
              {/each}
            </select>
          </label>
          {#if puzzles.setWeak.length}
            <div class="pz-weak" role="group" aria-labelledby="pz-set-weak">
              <span class="label" id="pz-set-weak" title={m.puzzles.weakTitle}>{m.puzzles.runs.set.weak}</span>
              {#each puzzles.setWeak as w (w.theme)}
                <button class="toggle" aria-pressed={puzzles.setTheme === w.theme} onclick={() => puzzles.chooseSetTheme(w.theme)}>{themeName(w.theme)}</button>
                <span class="pz-weak-n num">{#each weakCounts(w) as part (part)}<span>{part}</span>{/each}</span>
              {/each}
            </div>
          {/if}
        {/if}
        {#if puzzles.lichessReady}{@render level(run.phase === "running")}{/if}
        {#if run.phase === "running" || run.phase === "over"}
        <div class="pz-run" aria-live="off">
          <div class="pz-run-stat">
            <span class="label">{m.puzzles.runs.set.puzzle}</span>
            <span class="pz-score num">{fmt(m.puzzles.runs.set.progress, { n: run.phase === "running" ? Math.min(run.items.length + 1, setSize) : run.items.length, m: setSize })}</span>
          </div>
          <div class="pz-run-stat">
            <span class="label">{m.puzzles.runs.solved}</span>
            <span class="pz-score num">{run.score}</span>
          </div>
        </div>
        {/if}
        <p class="pz-count kvs">
          {#if run.phase === "running"}<span class="topic">{cap(themeName(run.theme ?? ""))}</span>{/if}
          {#if run.saved || run.info?.best !== null && run.info?.best !== undefined}
            {fmt(m.puzzles.runs.set.best, { n: run.saved?.best ?? run.info?.best ?? 0, m: setSize })}
          {:else}
            {m.puzzles.runs.set.noBest}
          {/if}
          {#if run.phase === "running"}<button class="link-btn" onclick={() => void puzzles.endRun()}>{m.puzzles.runs.set.end} <span class="kbd">Esc</span></button>{/if}
        </p>
      {:else if run}
        <div class="pz-run" aria-live="off">
          {#if run.info?.seconds}
            <div class="pz-run-stat">
              <span class="label">{m.puzzles.runs.timeLeft}</span>
              <span class="pz-clock num" class:low={run.phase === "running" && left !== null && left <= 10_000}>{clockText(left ?? 0)}</span>
            </div>
          {/if}
          <div class="pz-run-stat">
            <span class="label">{m.puzzles.runs.solved}</span>
            <span class="pz-score num">{run.score}</span>
          </div>
          <div class="pz-run-stat">
            <span class="label">{m.puzzles.runs.lives}</span>
            <span class="pz-lives" role="img" aria-label={fmt(m.puzzles.runs.livesLeft, { n: Math.max(0, lives - run.mistakes), m: lives })}>
              {#each Array.from({ length: lives }, (_, i) => i) as i (i)}
                <Heart size={18} strokeWidth={2} fill={i < lives - run.mistakes ? "currentColor" : "none"} class={i < lives - run.mistakes ? "on" : "off"} aria-hidden="true" />
              {/each}
            </span>
          </div>
        </div>
        <p class="pz-count">
          {#if run.phase === "over"}
            {fmt(m.puzzles.runs.bestWas, { n: run.saved?.best ?? run.info?.best ?? run.score })}
          {:else if run.info?.best !== null && run.info?.best !== undefined}
            {fmt(m.puzzles.runs.best, { n: run.info.best })}
          {:else}
            {m.puzzles.runs.noBest}
          {/if}
        </p>
      {/if}
    </header>

    <div class="panel-body" use:scrollEdge>
      {#if showPuzzle && p}
        <div class="section">
          {#if replaying && run?.replay !== null && run?.replay !== undefined}<p class="pz-replay">{fmt(m.puzzles.runs.replayOf, { n: run.replay + 1 })}</p>{/if}
          <div class="prompt"><SideSquare side={solver} label={null} size="lg" />{m.puzzles.toMove[solver]}</div>
          <div class="prompt-sub">{task}</div>
          {#if hintText && !finished}<p class="pz-hint"><Lightbulb size={16} strokeWidth={2} aria-hidden="true" />{hintText}</p>{/if}
          <p class="pz-feedback {feedback.tone ?? ''}" aria-live="polite">
            {#if feedback.tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if feedback.tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}
            {feedback.text}
          </p>
          {#if resultNote && !checked}<p class="pz-due">{resultNote}</p>{/if}
          {#if finished && puzzles.ratingChange !== null}
            <p class="pz-due">
              {fmt(m.puzzles.ratingChange, { change: `${puzzles.ratingChange >= 0 ? "+" : "−"}${Math.abs(puzzles.ratingChange)}`, rating: ratingText ?? "" })}
              {#if puzzles.result === "mistake" || puzzles.result === "hint"}{" "}{m.puzzles.ratingFirstTry}{/if}
            </p>
          {/if}
          {#if finished && p.source === "lichess" && !checked && !replaying}<p class="pz-due">{m.puzzles.lichessOnce}</p>{/if}
          {#if finished && puzzles.dueAt}<p class="pz-due">{fmt(m.puzzles.dueAgain, { when: when(puzzles.dueAt) })}</p>{/if}
        </div>

        {#if finished && !checked}
          <div class="section pz-after">
            <div class="label">{m.puzzles.solution}</div>
            <p class="pz-line san">{solution}</p>
            {#if p.source === "game"}
              <div class="label">{m.puzzles.why}</div>
              {#if why}
                <p class="cur-why main">{#each why.segments as seg, k (k)}{#if "text" in seg}{seg.text}{:else}<span class="why-mv" class:key={seg.key}>{seg.san}</span>{/if}{/each}</p>
              {:else}
                <p class="cur-why">{m.puzzles.noReason}</p>
              {/if}
            {:else}
              <p class="pz-from">{p.rating ? fmt(m.puzzles.fromLichessRated, { rating: p.rating }) : m.puzzles.fromLichess}</p>
              {#if p.source_url && p.id > 0}
                <div><button class="btn md" title={m.puzzles.openLichessTitle} onclick={() => void ipc.puzzleOpenSource(p.id)}>{m.puzzles.openLichess}</button></div>
              {/if}
            {/if}
            {#if from}
              <p class="pz-from">{from}</p>
              <div><button class="btn md" onclick={openGame}>{m.puzzles.openGame}</button></div>
            {/if}
            {#if shownThemes.length}
              <div class="label">{m.puzzles.themes}</div>
              <div class="pills">{#each shownThemes as t (t)}<span class="chip">{themeName(t)}</span>{/each}</div>
            {/if}
          </div>
        {/if}
      {/if}

      {#if inRun && run}
        {#if run.phase === "over" && !replaying}
          <div class="section pz-run-over">
            {#if isSet}
              <h2>{m.puzzles.runs.set.over}</h2>
              <p>
                {#if run.items.length < setSize}{m.puzzles.runs.set.ended}{" "}{/if}{fmt(m.puzzles.runs.set.result, { score: run.score, n: run.items.length, clean })}
                {#if newBest}<b class="pz-new-best">{m.puzzles.runs.newBest}</b>{/if}
              </p>
            {:else}
              <h2>{m.puzzles.runs.over}</h2>
              <p>{overReason} {fmt(m.puzzles.runs.result, { score: run.score, n: run.items.length })}{#if newBest}{" "}<b class="pz-new-best">{m.puzzles.runs.newBest}</b>{/if}</p>
              {#if hardest > 0}<p class="meta">{fmt(m.puzzles.runs.reached, { rating: hardest })}</p>{/if}
            {/if}
          </div>
        {/if}
        {#if run.items.length || run.phase === "running"}
          <div class="section">
            <div class="label">{isSet ? m.puzzles.runs.set.thisSet : m.puzzles.runs.thisRun}</div>
            <div class="history pz-history">
              {#each run.items as it, i (i)}
                {@const name = `${m.puzzles.results[it.result as keyof typeof m.puzzles.results]}${it.rating ? `, ${it.rating}` : ""}`}
                {#if run.phase === "over"}
                  <button class={it.result} aria-pressed={run.replay === i} title={name} aria-label={fmt(m.puzzles.runs.replayPuzzle, { n: i + 1, result: name })} onclick={() => puzzles.replay(i)}>
                    {@render resultIcon(it.result)}
                  </button>
                {:else}
                  <span class={it.result} title={name}>{@render resultIcon(it.result)}</span>
                {/if}
              {/each}
              {#if run.phase === "running"}<span class="now" aria-hidden="true">{run.items.length + 1}</span>{/if}
            </div>
            {#if run.phase === "over" && !replaying}<p class="meta pz-replay-hint">{m.puzzles.runs.replayHint}</p>{/if}
          </div>
        {/if}
        {#if run.phase !== "running" && !replaying && recent.length}
          <div class="section">
            <div class="pz-runs-head">
              <span class="label">{isSet ? m.puzzles.runs.lastSets : m.puzzles.runs.lastRuns}</span>
              <Spark values={recentScores} width={96} height={24} />
            </div>
            <ol class="pz-runs">
              {#each recent as r (r.id)}
                {@const [score, rest] = rowText(r)}
                <li><span class="when num">{shortDate(r.started_at)}</span><span class="pz-run-row"><span>{score}</span><span class="dim">{rest}</span></span></li>
              {/each}
            </ol>
          </div>
        {/if}
      {:else}
      <div class="section">
        <div class="label">{m.puzzles.session}</div>
        {#if puzzles.session.length}
          <div class="history pz-history">
            {#each puzzles.session as s, i (i)}
              <span class={s.result} title={m.puzzles.results[s.result]}>
                {#if s.result === "solved"}<Check size={16} strokeWidth={2.6} aria-hidden="true" />{:else if s.result === "mistake"}<Undo2 size={15} strokeWidth={2.2} aria-hidden="true" />{:else if s.result === "hint"}<Lightbulb size={15} strokeWidth={2.2} aria-hidden="true" />{:else}<X size={16} strokeWidth={2.6} aria-hidden="true" />{/if}
              </span>
            {/each}
          </div>
        {:else}
          <p class="meta">{m.puzzles.sessionEmpty}</p>
        {/if}
      </div>
      {/if}
    </div>

    <footer class="rv-foot pz-foot">
      {#if inRun && run}
        {#if checked}
          <button class="btn" onclick={() => void puzzles.endRun()}>{m.puzzles.runs.end} <span class="kbd">Esc</span></button>
        {:else if puzzles.inSet || replaying}
          <button class="btn" title={puzzles.hint === 0 ? m.puzzles.hintPieceTitle : m.puzzles.hintMoveTitle} disabled={!p || finished || puzzles.hint >= 2} onclick={() => puzzles.hintNext()}>
            <Lightbulb size={20} strokeWidth={2} aria-hidden="true" />{m.puzzles.hint} <span class="kbd">H</span>
          </button>
          <button class="btn" title={m.puzzles.showSolutionTitle} disabled={!p || finished} onclick={() => puzzles.showSolution()}>{m.puzzles.showSolution} <span class="kbd">S</span></button>
          {#if replaying}
            <button class="btn" class:primary={finished} onclick={() => puzzles.endReplay()}>{m.puzzles.runs.replayBack} <span class="kbd">Esc</span></button>
          {:else}
            <button class="btn" class:primary={finished} disabled={!finished} onclick={() => void puzzles.next()}>{m.puzzles.next} <span class="kbd">Space</span></button>
          {/if}
        {:else}
          <button class="btn primary" disabled={!run.info?.ready || run.phase === "starting" || puzzles.fetching} onclick={() => void puzzles.startRun()}>
            {run.phase === "over" ? m.puzzles.runs.again : m.puzzles.runs.start} <span class="kbd">Enter</span>
          </button>
        {/if}
      {:else}
        <button class="btn" title={puzzles.hint === 0 ? m.puzzles.hintPieceTitle : m.puzzles.hintMoveTitle} disabled={!p || finished || puzzles.hint >= 2} onclick={() => puzzles.hintNext()}>
          <Lightbulb size={20} strokeWidth={2} aria-hidden="true" />{m.puzzles.hint} <span class="kbd">H</span>
        </button>
        <button class="btn" title={m.puzzles.showSolutionTitle} disabled={!p || finished} onclick={() => puzzles.showSolution()}>{m.puzzles.showSolution} <span class="kbd">S</span></button>
        <button class="btn" class:primary={finished} disabled={!p} onclick={() => puzzles.next()}>{finished ? m.puzzles.next : m.puzzles.skip} <span class="kbd">Space</span></button>
      {/if}
    </footer>
  </aside>
</section>
{/if}
