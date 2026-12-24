<script lang="ts">
  // Puzzles: the board in the middle, seen from the side to move; the
  // panel's head has the settings folded into a sentence (mode, sources, difficulty, filters;
  // unfolded as choice rows in place of the task, remembered), the body the task and what
  // happened (the counts and your puzzle rating at the end of This session), and Hint / Show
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
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import Choice from "../components/Choice.svelte";
  import Board, { type Arrow, type SquareMark } from "../components/Board.svelte";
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
  import { ipc, type RunMode, type RunSummary } from "../lib/ipc";
  import { groupThemes, moveLabelAt, puzzleReason, puzzles, sanLine, sideOf, themeName as nameOf, type Color, type Difficulty, type Kind, type Mode, type Phase, type Source } from "../lib/puzzles.svelte";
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
      // Esc folds the settings first.
      if (e.key === "Escape" && puzzles.settingsOpen) {
        e.preventDefault();
        puzzles.toggleSettings(false);
        return;
      }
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
  const ratingText = $derived(puzzles.rating ? (puzzles.rating.provisional ? fmt(m.puzzles.about, { n: puzzles.rating.rating }) : String(puzzles.rating.rating)) : null);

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
    // The solver's side is "you": "your knight attacks their king and rook at once".
    return reason && p ? (sentences([reason], solver, "great", null, { user: solver, fen: p.fen, uci: p.solution[0] })[0] ?? null) : null;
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

  function openGame() {
    const g = p?.game;
    if (g) app.openReview(g.id, g.ply);
  }

  // The settings: behind the button in the title row (the sentence on hover), unfolded as choice
  // rows in place of the task.
  const modeGroup = $derived<"practice" | "run" | "theme">(puzzles.mode === "practice" ? "practice" : puzzles.mode === "theme" ? "theme" : "run");
  const modeOptions = (["practice", "run", "theme"] as const).map((v) => ({ value: v, label: m.puzzles.settings.modes[v] }));
  const runOptions = $derived((["clock3", "clock5", "lives"] as RunMode[]).map((v) => ({ value: v, label: m.puzzles.runs.modes[v], title: modeTitle(v) })));
  const levelOptions = difficulties.map((d) => ({ value: String(d), label: difficultyName[d] }));
  const sourceOptions = $derived(
    sourceList.map((s) => ({
      value: s,
      label: s === "game" ? m.puzzles.sourceGames : m.puzzles.sourceLichess,
      disabled: s === "lichess" && !lichessAvailable,
      title: s === "lichess" && !lichessAvailable ? m.puzzles.sourceLichessMissing : undefined,
    })),
  );
  function chooseMode(v: "practice" | "run" | "theme") {
    puzzles.setMode(v === "run" ? puzzles.lastRun : v);
  }
  const levelWord = $derived(m.puzzles.settings.say.levels[puzzles.difficulty === -1 ? "easier" : puzzles.difficulty === 1 ? "harder" : "normal"]);
  /** "a or b" for a filter with two of three values. */
  const orList = (items: string[]) => (items.length < 2 ? items.join("") : fmt(m.puzzles.settings.say.or, { a: items.slice(0, -1).join(", "), b: items[items.length - 1] }));
  /** The folded settings as a sentence, the filters in a second, quieter part. */
  const say = $derived.by((): { main: string; also: string } => {
    const t = m.puzzles.settings.say;
    if (puzzles.mode === "clock3" || puzzles.mode === "clock5" || puzzles.mode === "lives") return { main: t[puzzles.mode], also: "" };
    if (puzzles.mode === "theme") {
      const theme = themeName(puzzles.setTheme);
      return { main: puzzles.lichessReady ? fmt(t.setLevel, { theme, level: levelWord }) : fmt(t.set, { theme }), also: "" };
    }
    const both = lichessAvailable && puzzles.sources.length === 2;
    const source = both ? t.sources.both : puzzles.sources.includes("game") ? t.sources.game : t.sources.lichess;
    const main = puzzles.lichessOn ? fmt(t.practiceLevel, { source, level: levelWord }) : fmt(t.practice, { source });
    const f = puzzles.filters;
    const only: string[] = [];
    if (f.theme) only.push(fmt(t.theme, { theme: themeName(f.theme) }));
    if (f.kinds.length === 1) only.push(t.goals[f.kinds[0]]);
    if (f.colors.length === 1) only.push(fmt(t.side, { side: m.puzzles.colors[f.colors[0]] }));
    if (f.phases.length && f.phases.length < 3) only.push(fmt(t.phase, { phase: orList(f.phases.map((ph) => m.puzzles.phases[ph].toLowerCase())) }));
    return { main, also: only.length ? fmt(t.only, { list: only.join(", ") }) : "" };
  });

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

{#snippet settingsRows()}
  <div class="crows">
    <div class="crow">
      <span class="lab">{m.puzzles.settings.mode}</span>
      <div class="ctl"><Choice label={m.puzzles.settings.mode} options={modeOptions} value={modeGroup} onchange={chooseMode} /></div>
    </div>
    {#if modeGroup === "run"}
      <div class="crow">
        <span class="lab">{m.puzzles.settings.run}</span>
        <div class="ctl"><Choice label={m.puzzles.settings.run} options={runOptions} value={puzzles.mode as RunMode} onchange={(v) => puzzles.setMode(v)} /></div>
      </div>
    {/if}
    {#if !inRun}
      <div class="crow">
        <span class="lab">{m.puzzles.settings.from}</span>
        <div class="ctl"><Choice multi label={m.puzzles.sources} options={sourceOptions} values={puzzles.sources.length === 2 ? [] : puzzles.sources} onchangeall={(v) => puzzles.setSources(v)} /></div>
      </div>
    {/if}
    {#if (!inRun && puzzles.lichessOn) || (isSet && puzzles.lichessReady)}
      <div class="crow">
        <span class="lab">{m.puzzles.settings.level}</span>
        <div class="ctl"><Choice label={m.puzzles.difficulty} options={levelOptions} value={String(puzzles.difficulty)} disabled={run?.phase === "running"} onchange={(v) => puzzles.setDifficulty(Number(v) as Difficulty)} /></div>
      </div>
    {/if}
    {#if !inRun}
      <div class="crow">
        <span class="lab">{m.puzzles.settings.goal}</span>
        <div class="ctl"><Choice multi label={m.puzzles.settings.goal} options={kinds.map((k) => ({ value: k, label: m.puzzles.kinds[k] }))} values={puzzles.filters.kinds} onchangeall={(v) => puzzles.setFilters((f) => (f.kinds = v))} /></div>
      </div>
      <div class="crow">
        <span class="lab">{m.puzzles.settings.side}</span>
        <div class="ctl"><Choice multi label={m.puzzles.settings.side} options={colors.map((c) => ({ value: c, label: m.puzzles.colors[c] }))} values={puzzles.filters.colors} onchangeall={(v) => puzzles.setFilters((f) => (f.colors = v))} /></div>
      </div>
      <div class="crow">
        <span class="lab">{m.puzzles.settings.phase}</span>
        <div class="ctl"><Choice multi label={m.puzzles.settings.phase} options={phases.map((ph) => ({ value: ph, label: m.puzzles.phases[ph] }))} values={puzzles.filters.phases} onchangeall={(v) => puzzles.setFilters((f) => (f.phases = v))} /></div>
      </div>
      <div class="crow">
        <span class="lab">{m.puzzles.settings.theme}</span>
        <div class="ctl">
          <select class="select" aria-label={m.puzzles.themeLabel} value={puzzles.filters.theme} onchange={(e) => puzzles.setFilters((f) => (f.theme = e.currentTarget.value))}>
            <option value="">{m.puzzles.anyTheme}</option>
            {@render themeOptions(puzzles.weakOffered, themeGroups)}
          </select>
        </div>
      </div>
    {:else if isSet}
      <div class="crow">
        <span class="lab">{m.puzzles.settings.theme}</span>
        <div class="ctl">
          <select class="select" aria-label={m.puzzles.runs.set.theme} value={puzzles.setTheme} disabled={run?.phase === "running"} onchange={(e) => puzzles.chooseSetTheme(e.currentTarget.value)}>
            {#if !puzzles.setThemes.includes(puzzles.setTheme)}<option value={puzzles.setTheme}>{themeName(puzzles.setTheme)}</option>{/if}
            {@render themeOptions(puzzles.setWeak, setThemeGroups)}
          </select>
        </div>
      </div>
    {/if}
  </div>
  <div class="pz-settings-foot">
    {#if !inRun && puzzles.filtered > 0}<button class="link-btn" onclick={() => puzzles.setFilters((f) => Object.assign(f, { kinds: [], colors: [], phases: [], theme: "" }))}>{m.puzzles.settings.reset}</button>{/if}
    <button class="btn sm" onclick={() => puzzles.toggleSettings(false)}>{m.puzzles.settings.done}</button>
  </div>
{/snippet}

{#snippet themeOptions(weak: { theme: string; allowed: number; missed: number }[], groups: { group: string; themes: string[] }[])}
  {#if weak.length}
    <optgroup label={m.puzzles.settings.weakGroup}>
      {#each weak as w (w.theme)}<option value={w.theme}>{fmt(m.puzzles.settings.weakOption, { theme: cap(themeName(w.theme)), counts: weakCounts(w).join(", ") })}</option>{/each}
    </optgroup>
  {/if}
  {#each groups as g (g.group)}
    <optgroup label={m.puzzles.themeGroups[g.group as keyof typeof m.puzzles.themeGroups]}>
      {#each g.themes as t (t)}<option value={t}>{cap(themeName(t))}</option>{/each}
    </optgroup>
  {/each}
{/snippet}

{#snippet resultIcon(result: string)}
  {#if result === "solved"}<Check size={16} strokeWidth={2.6} aria-hidden="true" />{:else if result === "mistake"}<Undo2 size={15} strokeWidth={2.2} aria-hidden="true" />{:else if result === "hint"}<Lightbulb size={15} strokeWidth={2.2} aria-hidden="true" />{:else}<X size={16} strokeWidth={2.6} aria-hidden="true" />{/if}
{/snippet}

{#if puzzles.category === "endgames"}
<Endgames />
{:else}
<!-- Where the puzzle comes from: your game in the review, or its page on Lichess. -->
{#snippet openSource()}
  {#if p?.game}
    <button class="btn" onclick={openGame}>{m.puzzles.openGame}</button>
  {:else if p?.source_url && p.id > 0}
    {@const id = p.id}
    <button class="btn" title={m.puzzles.openLichessTitle} onclick={() => void ipc.puzzleOpenSource(id)}>{m.puzzles.openLichess}</button>
  {/if}
{/snippet}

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
      <!-- The title row: Puzzles | Endgames, at its right the settings button:
           it names what runs and carries the number of filters set; the sentence
           of what is set on hover. It opens the settings in the task's place. -->
      <div class="pz-title">
        <PuzzleCategory />
        <button
          class="btn md filter-btn pz-set-btn"
          aria-expanded={puzzles.settingsOpen}
          aria-controls="pz-settings"
          aria-label={fmt(m.puzzles.settings.buttonLabel, { mode: m.puzzles.runs.modes[puzzles.mode] }) + (!inRun && puzzles.filtered > 0 ? ", " + fmt(m.games.filtersActive, { n: puzzles.filtered }) : "")}
          title={[say.main, say.also, m.puzzles.settings.changeTitle].filter(Boolean).join(" ")}
          onclick={() => puzzles.toggleSettings()}
        >
          <SlidersHorizontal size={18} strokeWidth={1.9} aria-hidden="true" />{m.puzzles.runs.modes[puzzles.mode]}
          {#if !inRun && puzzles.filtered > 0}<span class="badge-count" aria-hidden="true">{puzzles.filtered}</span>{/if}
        </button>
      </div>
      {#if !inRun}
        {#if dbUpdate}
          <p class="pz-notice">{m.puzzles.lichessUpdate} <button class="link-btn" onclick={() => app.showSettings("puzzles")}>{m.puzzles.lichessUpdateOpen}</button></p>
        {/if}
      {:else if run && isSet}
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
        {#if run.phase !== "over"}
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
        {/if}
        {#if run.phase !== "running" || run.info?.best}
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
      {/if}
    </header>

    <div class="panel-body" use:scrollEdge>
      {#if puzzles.settingsOpen}
        <div class="pz-settings" id="pz-settings">
          {@render settingsRows()}
        </div>
      {:else}
      {#if showPuzzle && p}
        <div class="section">
          {#if replaying && run?.replay !== null && run?.replay !== undefined}<p class="pz-replay">{fmt(m.puzzles.runs.replayOf, { n: run.replay + 1 })}</p>{/if}
          {#if finished}
            <div class="prompt pz-result {feedback.tone ?? ''}" aria-live="polite">{#if feedback.tone === "ok"}<Check size={26} strokeWidth={2.6} aria-hidden="true" />{:else}<X size={26} strokeWidth={2.6} aria-hidden="true" />{/if}{feedback.text}</div>
          {:else}
            <div class="prompt">{m.puzzles.toMove[solver]}</div>
            <div class="prompt-sub">{task}</div>
            {#if p.source === "game" && p.game && !checked}<p class="pz-origin">{fmt(m.puzzles.fromYours, { name: p.game.opponent })}</p>{/if}
          {/if}
          {#if hintText && !finished}<p class="pz-hint"><Lightbulb size={16} strokeWidth={2} aria-hidden="true" />{hintText}</p>{/if}
          {#if !finished}
          <p class="pz-feedback {feedback.tone ?? ''}" aria-live="polite">
            {#if feedback.tone === "ok"}<Check size={18} strokeWidth={2.4} aria-hidden="true" />{:else if feedback.tone === "bad"}<X size={18} strokeWidth={2.4} aria-hidden="true" />{/if}
            {feedback.text}
          </p>
          {/if}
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
                <p class="cur-why main">{#each why.segments as seg, k (k)}{seg.text}{/each}</p>
              {:else}
                <p class="cur-why">{m.puzzles.noReason}</p>
              {/if}
            {:else}
              <p class="pz-from">{p.rating ? fmt(m.puzzles.fromLichessRated, { rating: p.rating }) : m.puzzles.fromLichess}</p>
            {/if}
            {#if from}
              <p class="pz-from">{from}</p>
            {/if}
            {#if shownThemes.length}
              <div class="label">{m.puzzles.themes}</div>
              <p class="pz-from">{cap(shownThemes.map(themeName).join(", "))}</p>
            {/if}
          </div>
        {/if}
      {/if}

      {#if inRun && run}
        {#if run.phase === "over" && !replaying}
          <div class="section pz-run-over">
            {#if isSet}
              <div class="prompt">{m.puzzles.runs.set.over}</div>
              <p class="prompt-sub">
                {#if run.items.length < setSize}{m.puzzles.runs.set.ended}{" "}{/if}{fmt(m.puzzles.runs.set.result, { score: run.score, n: run.items.length, clean })}
                {#if newBest}<b class="pz-new-best">{m.puzzles.runs.newBest}</b>{/if}
              </p>
            {:else}
              <div class="prompt num">{fmt(m.puzzles.runs.result, { score: run.score, n: run.items.length })}</div>
              <p class="prompt-sub">{overReason}{#if newBest}{" "}<b class="pz-new-best">{m.puzzles.runs.newBest}</b>{/if}</p>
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
      {#if p || puzzles.session.length}
      <div class="section pz-session">
        {#if puzzles.session.length}
          <div class="label">{m.puzzles.session}</div>
          <div class="history pz-history">
            {#each puzzles.session as s, i (i)}
              <span class={s.result} title={m.puzzles.results[s.result]}>
                {#if s.result === "solved"}<Check size={16} strokeWidth={2.6} aria-hidden="true" />{:else if s.result === "mistake"}<Undo2 size={15} strokeWidth={2.2} aria-hidden="true" />{:else if s.result === "hint"}<Lightbulb size={15} strokeWidth={2.2} aria-hidden="true" />{:else}<X size={16} strokeWidth={2.6} aria-hidden="true" />{/if}
              </span>
            {/each}
          </div>
        {/if}
        <div class="pz-sess-foot">
          <p class="pz-count kvs">
            {#each (["due", "fresh", "later"] as const).filter((k) => puzzles.counts[k] > 0) as key (key)}
              <span class="count"><b class="num">{puzzles.counts[key].toLocaleString("en-GB")}</b>{m.puzzles.countWords[key]}</span>
            {/each}
          </p>
          {#if puzzles.lichessOn && ratingText}
            <span class="pz-rating" title={puzzles.rating?.from_lichess ? m.puzzles.ratingFromLichess : m.puzzles.ratingTitle}>{m.puzzles.rating} <b class="num">{ratingText}</b></span>
          {/if}
        </div>
      </div>
      {/if}
      {/if}
      {/if}
    </div>

    {#if inRun || p}
    <footer class="rv-foot pz-foot">
      {#if inRun && run}
        {#if checked}
          <button class="btn" onclick={() => void puzzles.endRun()}>{m.puzzles.runs.end} <span class="kbd">Esc</span></button>
        {:else if puzzles.inSet || replaying}
          {#if finished}
            {@render openSource()}
          {:else}
          <button class="btn" title={puzzles.hint === 0 ? m.puzzles.hintPieceTitle : m.puzzles.hintMoveTitle} disabled={!p || finished || puzzles.hint >= 2} onclick={() => puzzles.hintNext()}>
            <Lightbulb size={20} strokeWidth={2} aria-hidden="true" />{m.puzzles.hint} <span class="kbd">H</span>
          </button>
          <button class="btn" title={m.puzzles.showSolutionTitle} disabled={!p || finished} onclick={() => puzzles.showSolution()}>{m.puzzles.showSolution} <span class="kbd">S</span></button>
          {/if}
          {#if replaying}
            <button class="btn" class:primary={finished} onclick={() => puzzles.endReplay()}>{m.puzzles.runs.replayBack} <span class="kbd">Esc</span></button>
          {:else if finished}
            <button class="btn primary" onclick={() => void puzzles.next()}>{m.puzzles.next} <span class="kbd">Space</span></button>
          {/if}
        {:else}
          <button class="btn primary" disabled={!run.info?.ready || run.phase === "starting" || puzzles.fetching} onclick={() => void puzzles.startRun()}>
            {run.phase === "over" ? m.puzzles.runs.again : m.puzzles.runs.start} <span class="kbd">Enter</span>
          </button>
        {/if}
      {:else if finished && p}
        {@render openSource()}
        <button class="btn primary" onclick={() => puzzles.next()}>{m.puzzles.next} <span class="kbd">Space</span></button>
      {:else}
        <button class="btn" title={puzzles.hint === 0 ? m.puzzles.hintPieceTitle : m.puzzles.hintMoveTitle} disabled={!p || finished || puzzles.hint >= 2} onclick={() => puzzles.hintNext()}>
          <Lightbulb size={20} strokeWidth={2} aria-hidden="true" />{m.puzzles.hint} <span class="kbd">H</span>
        </button>
        <button class="btn" title={m.puzzles.showSolutionTitle} disabled={!p || finished} onclick={() => puzzles.showSolution()}>{m.puzzles.showSolution} <span class="kbd">S</span></button>
        <button class="btn" disabled={!p} onclick={() => puzzles.next()}>{m.puzzles.skip} <span class="kbd">Space</span></button>
      {/if}
    </footer>
    {/if}
  </aside>
</section>
{/if}
