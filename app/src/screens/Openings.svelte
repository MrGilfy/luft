<script lang="ts">
  // Openings. The
  // Library and Train lists are a page over the full width; an opening sits beside the board with
  // its text, its main line to step through and Learn this. Never next to the Play view (rule 1).
  import { onMount } from "svelte";
  import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
  import Check from "@lucide/svelte/icons/check";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ChevronsLeft from "@lucide/svelte/icons/chevrons-left";
  import Info from "@lucide/svelte/icons/info";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import Search from "@lucide/svelte/icons/search";
  import Board from "../components/Board.svelte";
  import OpeningDrill from "../components/OpeningDrill.svelte";
  import Explorer from "../components/Explorer.svelte";
  import OpeningLesson from "../components/OpeningLesson.svelte";
  import LessonWhatIf from "../components/LessonWhatIf.svelte";
  import GraduationCap from "@lucide/svelte/icons/graduation-cap";
  import SidePawn from "../components/SidePawn.svelte";
  import Choice from "../components/Choice.svelte";
  import { drill } from "../lib/drill.svelte";
  import { lessonRun } from "../lib/lessonRun.svelte";
  import { inApp } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import { fmt, m } from "../lib/i18n";
  import type { LearnedLine, OpeningCard, OpeningGroup, OpeningLine, Side } from "../lib/ipc";
  import { isDue, isMine, moveText, openings as op, rowVariation, shortName, trainDates } from "../lib/openings.svelte";
  import { scrollEdge } from "../lib/scrollEdge";

  const t = m.openings;
  const GROUPS: OpeningGroup[] = ["e4", "d4", "flank", "other"];

  onMount(() => {
    void op.load().then(devDrill);
    const onKey = (e: KeyboardEvent) => {
      if (!op.opening || drill.active() || lessonRun.active() || e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.target instanceof HTMLInputElement) return;
      const n = op.moves().uci.length;
      const keys: Record<string, () => void> = {
        ArrowLeft: () => op.goTo(op.ply - 1),
        ArrowRight: () => op.goTo(op.ply + 1),
        Home: () => op.goTo(0),
        End: () => op.goTo(n),
        f: () => (op.flipped = !op.flipped),
        F: () => (op.flipped = !op.flipped),
        Escape: () => op.close(),
      };
      const action = keys[e.key];
      if (!action) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // Read again whenever the list changes.
  const now = $derived.by(() => {
    void op.learned;
    return Date.now();
  });
  const due = $derived(op.dueCount(now));
  const grouped = $derived(
    GROUPS.map((g) => ({ g, cards: (op.cards ?? []).filter((c) => c.side === op.side && c.group === g) })).filter((x) => x.cards.length),
  );
  const line = $derived(op.line());
  const shown = $derived(op.moves());
  const board = $derived(op.board());
  const learnedNow = $derived(op.learnedNow());
  /** A lesson: a library opening's main line, learned as the side that chooses it. */
  const canLesson = $derived(!!op.opening?.in_library && !op.variation && op.learnSide === op.opening?.main.side);

  function learnNow() {
    const o = op.opening;
    if (!o) return;
    op.show(null);
    void lessonRun.start(o.id, o.name);
  }

  function dates(l: LearnedLine): { next: string; last: string } {
    const { next, last } = trainDates(l, now);
    return {
      next: next.key === "days" ? fmt(t.when.days, { n: next.n }) : t.when[next.key],
      last: last.key === "days" ? fmt(t.practiced.days, { n: last.n }) : t.practiced[last.key],
    };
  }

  /** Drill: the lines due (the earliest first), or the one picked followed by the due ones.
   *  `anyway`: nothing is due, so all lines, the soonest due first (the list's order). */
  function train(first: LearnedLine | null = null, anyway = false) {
    const due = anyway ? op.learned : op.learned.filter((l) => isDue(l, Date.now()) && l.id !== first?.id);
    const list = first ? [first, ...due] : due;
    if (list.length) drill.start(list, 0, (saved) => op.saved(saved));
  }

  /** Design checks in a plain browser (dev only): `&drill` starts the due lines, `&drill=wrong`
   *  then plays a wrong first move, `&drill=done` skips to the end of the line, `&drill=playon`
   *  to playing on against Stockfish. */
  function devDrill() {
    if (inApp || !import.meta.env.DEV) return;
    // `&lesson=italian` starts its lesson, `&ply=5` at that move, `&try` in the Try phase.
    const p = new URLSearchParams(location.search);
    const lesson = p.get("lesson");
    if (lesson) {
      void lessonRun.start(lesson, op.cards?.find((c) => c.id === lesson)?.name ?? lesson, Number(p.get("ply") ?? 0)).then(() => {
        if (p.has("try")) lessonRun.toTry();
        // `&done`: Try played to its end (the lesson's last screen).
        if (p.has("done")) drill.devSkip();
        // `&whatif`: the list of their other moves, `&whatif=0` the first of them.
        if (p.has("whatif")) lessonRun.toWhatIf(p.get("whatif") ? Number(p.get("whatif")) : null);
        // `&moves=N`: N of your moves in Try played right (the explorer's answers to the last).
        const moves = Number(p.get("moves") ?? 0);
        void (async () => {
          for (let k = 0; k < moves; k++) {
            for (let wait = 0; wait < 40 && !(drill.phase === "ask" && drill.expected()); wait++) await new Promise((r) => setTimeout(r, 100));
            const u = drill.expected();
            if (u) drill.play(u.slice(0, 2), u.slice(2, 4));
          }
        })();
        // `&wrong`: a wrong first move in Try (the lesson's sentence as the hint).
        if (p.has("wrong") && drill.expected()) {
          const want = drill.expected()!;
          const wrong = [...drill.dests()].flatMap(([o, ds]) => ds.map((d) => o + d)).find((u) => u !== want);
          if (wrong) drill.play(wrong.slice(0, 2), wrong.slice(2, 4));
        }
      });
      return;
    }
    const mode = new URLSearchParams(location.search).get("drill");
    if (mode === null) return;
    train();
    if (mode === "wrong" && drill.expected()) {
      const want = drill.expected()!;
      const wrong = [...drill.dests()].flatMap(([o, ds]) => ds.map((d) => o + d)).find((u) => u !== want);
      if (wrong) drill.play(wrong.slice(0, 2), wrong.slice(2, 4));
    }
    if (mode === "done" || mode === "playon") {
      settings.value.openings.play_on = mode === "playon";
      drill.devSkip();
    }
  }

  /** A variation row is current when the line shown is one of its lines. */
  const isCurrent = (lines: OpeningLine[]) => !!op.variation && lines.some((l) => l.name === op.variation!.name);
</script>

{#snippet card(c: OpeningCard, name: string, sub: string, uci: string[] | null, marked: boolean)}
  <button class="lib-card" onclick={() => void op.open(c.id, uci)}>
    <Board mini fen={c.fen} orientation={marked ? c.side : op.side} lastMove={c.last ? [c.last.slice(0, 2), c.last.slice(2, 4)] : undefined} />
    <span class="lib-card-name">{#if marked}<SidePawn side={c.side} label={t.chosenBy[c.side]} size="sm" />{/if}{name}{#if sub}<span class="lib-card-sub">{sub}</span>{/if}</span>
  </button>
{/snippet}

{#snippet lineSide(l: OpeningLine)}
  <SidePawn side={l.side} label={l.side_open ? t.sideOpen : t.chosenBy[l.side]} size="sm" />
{/snippet}

{#snippet sideSwitch()}
  <Choice inline label={t.sideLabel} options={(["white", "black"] as const).map((s) => ({ value: s, label: t.sides[s], title: t.sideTitle[s] }))} value={op.side} onchange={(s) => op.setSide(s)} />
{/snippet}

{#if drill.active()}
  <OpeningDrill />
{:else if lessonRun.active() && lessonRun.phase === "whatIf"}
  <LessonWhatIf />
{:else if lessonRun.active()}
  <OpeningLesson />
{:else if op.opening && line}
  {@const o = op.opening}
  <section class="screen op" aria-label={t.title}>
    <div class="stage">
      <div class="board-col">
        <div class="board-row no-eval">
          <Board fen={board.fen} orientation={op.orientation()} turn={board.turn} lastMove={board.last} />
        </div>
      </div>
    </div>

    <aside class="panel rv-panel op-panel" aria-label={t.panel}>
      <div class="panel-body" use:scrollEdge>
        <div class="section">
          <button class="btn sm ghost lib-back" title={t.backTitle} onclick={() => op.close()}><ChevronLeft size={16} aria-hidden="true" />{t.back[op.from]}</button>
          <h1 class="lib-title">{o.name}</h1>
          {#if o.text}<p class="lib-text">{o.text}</p>{:else}<p class="lib-text none">{t.noText}</p>{/if}
          {#if op.error}<p class="status-error" role="alert">{op.error}</p>{/if}
        </div>

        <div class="section">
          <div class="lib-line-head">
            <span class="lib-line-name">{@render lineSide(line)}{op.variation ? shortName(o.name, line.name) || t.mainLine : t.mainLine}</span>
            <span class="op-path-tools">
              <button class="btn ghost icon-sm" title={t.start} aria-label={t.start} onclick={() => op.goTo(0)}><ChevronsLeft aria-hidden="true" /></button>
              <button class="btn ghost icon-sm" title={t.prev} aria-label={t.prev} onclick={() => op.goTo(op.ply - 1)}><ChevronLeft aria-hidden="true" /></button>
              <button class="btn ghost icon-sm" title={t.next} aria-label={t.next} onclick={() => op.goTo(op.ply + 1)}><ChevronRight aria-hidden="true" /></button>
              <button class="btn ghost icon-sm" title={t.flip} aria-label={t.flip} onclick={() => (op.flipped = !op.flipped)}><ArrowUpDown aria-hidden="true" /></button>
            </span>
          </div>
          <div class="lib-moves" aria-label={t.movesLabel}>
            {#each shown.san as san, i (i)}
              {@const answer = shown.answer && i === shown.san.length - 1}
              <button class:mine={isMine(i, op.learnSide)} class:answer aria-current={i + 1 === op.ply ? "true" : undefined} title={answer ? t.yourAnswerTitle : undefined} onclick={() => op.goTo(i + 1)}>{moveText(i, san)}{#if answer}<span class="lib-answer">{t.yourAnswer}</span>{/if}</button>
            {/each}
          </div>
          {#if op.variation}<button class="link-btn" onclick={() => op.show(null)}>{t.toMain}</button>{/if}
          <div class="lib-learn-as">
            <span class="lib-learn-as-label">{t.learnAs}</span>
            <Choice inline label={t.learnAs} options={(["white", "black"] as const).map((s) => ({ value: s, label: m.games.sides[s], title: t.learnAsSides[s] }))} value={op.learnSide} onchange={(s) => op.setLearnSide(s)}>
              {#snippet item(o)}<span><SidePawn side={o.value} label={null} size="sm" />{o.label}</span>{/snippet}
            </Choice>
          </div>
          <Explorer fen={board.fen} mark={op.ply < shown.uci.length ? { uci: shown.uci[op.ply], label: "line" } : null} />
        </div>

        {#if o.variations.length}
          <div class="section">
            <details class="lib-vars" bind:open={op.varsOpen}>
              <summary><ChevronRight size={16} aria-hidden="true" />{t.variations} <span class="n">{o.variations.length}</span></summary>
              <ul class="lib-rows">
                {#each o.variations as v (v.short)}
                  {@const cur = isCurrent(v.lines)}
                  <li>
                    <button class="lib-row" aria-current={op.variation?.name === v.lines[0].name ? "true" : undefined} onclick={() => op.show(v.lines[0])}>
                      <span class="lib-row-name">{@render lineSide(v.lines[0])}{v.short}</span>{#if v.lines.length > 1}<span class="n">{v.lines.length}</span>{/if}
                    </button>
                  </li>
                  {#if cur}
                    {#each v.lines.slice(1) as l (l.name)}
                      <li><button class="lib-row sub" aria-current={op.variation?.name === l.name ? "true" : undefined} onclick={() => op.show(l)}><span class="lib-row-name">{@render lineSide(l)}{l.name.split(", ").slice(1).join(", ")}</span></button></li>
                    {/each}
                  {/if}
                {/each}
              </ul>
            </details>
          </div>
        {/if}
      </div>
          <footer class="rv-foot lib-foot">
            {#if canLesson}
              <button class="btn primary" title={t.learnNowTitle} onclick={learnNow}><GraduationCap size={16} strokeWidth={2.2} aria-hidden="true" />{t.learnNow}</button>
            {/if}
            {#if learnedNow}
              {@const id = learnedNow.id}
              <span class="lib-learned"><Check size={18} strokeWidth={2.4} aria-hidden="true" />{t.learned}</span>
              <button class="btn" title={t.removeTitle} disabled={op.busy} onclick={() => void op.unlearn(id)}>{t.remove}</button>
            {:else}
              <button class="btn" class:primary={!canLesson} title={t.learnTitle} disabled={op.busy} onclick={() => void op.learn()}><Plus size={16} strokeWidth={2.4} aria-hidden="true" />{t.learn}</button>
            {/if}
          </footer>
    </aside>
  </section>
{:else}
  <section class="lib-page" aria-label={t.title}>
    <div class="lib-wrap" class:tr-wrap={op.tab === "train"}>
      <header class="lib-head">
        <h1>{t.title}</h1>
        <div class="tabs" role="tablist" aria-label={t.tabsLabel}>
          <button role="tab" aria-selected={op.tab === "library"} onclick={() => op.setTab("library")}>{t.tabs.library}</button>
          <button role="tab" aria-selected={op.tab === "train"} onclick={() => op.setTab("train")}>
            {t.tabs.train}{#if due}<span class="tab-count num" aria-label={fmt(t.dueCount, { n: due })}>{due}</span>{/if}
          </button>
        </div>
        {#if op.tab === "library"}
        <div class="lib-search">
          <label class="search">
            <Search aria-hidden="true" />
            <input class="field" type="search" placeholder={t.search} aria-label={t.search} value={op.query} oninput={(e) => op.setQuery(e.currentTarget.value)} />
          </label>
        </div>
          {@render sideSwitch()}
        {/if}
      </header>

      {#if op.error}<p class="status-error lib-none" role="alert">{fmt(t.loadError, { error: op.error })}</p>{/if}

      {#if op.tab === "library"}
        {#if op.query.trim()}
          {@const r = op.results}
          {#if r}
            {#if r.openings.length}
              <h2 class="lib-h">{t.found.openings}</h2>
              <div class="lib-grid">
                {#each r.openings as c (c.id)}{@render card(c, c.name, c.side !== op.side ? t.asOther[c.side as Side] : "", null, true)}{/each}
              </div>
            {/if}
            {#if r.variations.length}
              <h2 class="lib-h">{t.found.variations}</h2>
              <div class="lib-grid">
                {#each r.variations as v (v.card.id + v.line.name)}{@render card(v.card, v.short, v.card.name, v.line.uci, true)}{/each}
              </div>
              {#if r.more}<p class="lib-none">{fmt(t.more, { n: r.more })}</p>{/if}
            {/if}
            {#if !r.openings.length && !r.variations.length}<p class="lib-none">{fmt(t.noneFound, { q: op.query.trim() })}</p>{/if}
          {/if}
        {:else}
          {#each grouped as { g, cards } (g)}
            <h2 class="lib-h">{t.groups[op.side][g]}</h2>
            <div class="lib-grid">
              {#each cards as c (c.id)}{@render card(c, c.name, "", null, false)}{/each}
            </div>
          {/each}
        {/if}
      {:else if !op.learned.length}
        <div class="page-empty">
          <h2>{t.trainEmptyTitle}</h2>
          <p>{t.trainEmpty}</p>
          <button class="btn md primary" onclick={() => op.setTab("library")}>{t.openLibrary}</button>
        </div>
      {:else}
        <div class="tr-top">
          <span class="tr-due-count">
            {due === 0 ? t.dueNone : due === 1 ? t.dueOne : fmt(t.due, { n: due })}
            <button type="button" class="info" title={t.rule} aria-label={t.rule}><Info size={18} aria-hidden="true" /></button>
          </span>
          {#if due}
            <button class="btn primary" onclick={() => train()}><Play size={18} aria-hidden="true" />{t.train}</button>
          {:else}
            <button class="btn" title={t.practiceAnywayTitle} onclick={() => train(null, true)}><Play size={18} aria-hidden="true" />{t.practiceAnyway}</button>
          {/if}
        </div>
        <ul class="tr-list" aria-label={t.listLabel}>
          {#each op.learned as l (l.id)}
            {@const v = rowVariation(l, op.learned, t.mainLine)}
            {@const dueNow = isDue(l, now)}
            {@const d = dates(l)}
            <li>
              <button title={fmt(t.rowTitle, { name: l.name })} onclick={() => train(l)}>
                <span class="name"><SidePawn side={l.side} label={t.sides[l.side]} />{l.opening_name}{#if v}<span class="var">{v}</span>{/if}</span>
                <span class="when"><span class="next" class:now={dueNow}>{d.next}</span><span class="last">{d.last}</span></span>
              </button>
              <button class="tr-show" title={fmt(t.showTitle, { name: l.name })} aria-label={fmt(t.showTitle, { name: l.name })} onclick={() => void op.open(l.opening, l.moves, l.side as Side)}><BookOpen size={16} aria-hidden="true" /></button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>
{/if}
