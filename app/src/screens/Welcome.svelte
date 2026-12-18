<script lang="ts">
  // First start: a short setup in three steps, each fitting 1000 × 660 without scrolling:
  // 1 the coach, 2 the accounts, 3 the engine (on Windows with the update question). Everything is
  // optional: "Skip setup" starts at once with what is set. No tour. Draft: design/welcome-steps/.
  //
  // Keys: Enter = Next (Start on the last step), Esc = Back, arrows choose the coach in step 1;
  // never while typing in a field, so Enter there still links the account.
  import { onMount, tick } from "svelte";
  import AccountField from "../components/AccountField.svelte";
  import BrandMark from "../components/BrandMark.svelte";
  import CoachChoice from "../components/CoachChoice.svelte";
  import EngineStatus from "../components/EngineStatus.svelte";
  import { VOICES } from "../lib/coach";
  import { engine } from "../lib/engine.svelte";
  import { fmt, m } from "../lib/i18n";
  import { inApp } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import { update } from "../lib/update.svelte";
  import Choice from "../components/Choice.svelte";

  const TOTAL = 3;
  /** Design checks in a plain browser may open a step directly: `?step=3`. */
  function firstStep(): number {
    if (inApp || !import.meta.env.DEV || typeof location === "undefined") return 1;
    const n = Number(new URLSearchParams(location.search).get("step"));
    return n >= 1 && n <= TOTAL ? n : 1;
  }
  let step = $state(firstStep());
  let heading = $state<HTMLHeadingElement>();

  /** The chosen coach's sample: the same blunder in each voice. */
  const voice = $derived(settings.value.review.voice);
  const sample = $derived(
    voice === "burl" || voice === "mila"
      ? { label: fmt(m.welcome.sampleCoach, { name: m.coaches[voice].name }), text: m.coaches[voice].sample }
      : { label: m.welcome.samplePlain, text: m.coaches.none.sample },
  );

  onMount(() => {
    void engine.check();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  function finish() {
    void settings.update((s) => (s.onboarded = true));
  }

  async function go(to: number) {
    step = Math.min(TOTAL, Math.max(1, to));
    await tick();
    heading?.focus();
  }

  function next() {
    if (step === TOTAL) finish();
    else void go(step + 1);
  }

  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
    const target = e.target as HTMLElement | null;
    const typing = !!target?.closest("input, textarea, select, [contenteditable]");
    const onButton = !!target?.closest("button, a");
    if (e.key === "Enter" && !typing && !onButton) {
      e.preventDefault();
      next();
    } else if (e.key === "Escape" && !typing && step > 1) {
      e.preventDefault();
      void go(step - 1);
    } else if (step === 1 && !typing && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) {
      e.preventDefault();
      const delta = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1;
      const i = VOICES.indexOf(settings.value.review.voice);
      const to = VOICES[(i + delta + VOICES.length) % VOICES.length];
      void settings.update((s) => (s.review.voice = to));
    }
  }
</script>

<section class="setup" aria-labelledby="setup-title">
  <div class="top">
    <div class="setup-brand"><BrandMark />{m.app.name}</div>
    <button class="link-btn skip" onclick={finish}>{m.welcome.skip}</button>
  </div>

  <div class="body">
    <div class="column">
      <p class="count">{fmt(m.welcome.step, { n: step, total: TOTAL })}</p>
      {#if step === 1}
        <h1 id="setup-title" tabindex="-1" bind:this={heading}>{m.welcome.coachTitle}</h1>
        <p class="intro">{m.welcome.coachIntro}</p>
        <CoachChoice compact labelledby="setup-title" />
        <div class="sample" aria-live="polite">
          <span class="sample-label">{sample.label}</span>
          <p class="sample-text">“{sample.text}”</p>
        </div>
      {:else if step === 2}
        <h1 id="setup-title" tabindex="-1" bind:this={heading}>{m.welcome.accountsTitle}</h1>
        <p class="intro">{m.welcome.accountsIntro}</p>
        <div class="group">
          <AccountField platform="chesscom" />
          <AccountField platform="lichess" />
        </div>
        <p class="note">{m.welcome.fairPlay}</p>
      {:else}
        <h1 id="setup-title" tabindex="-1" bind:this={heading}>{m.welcome.engineTitle}</h1>
        <p class="intro">{m.welcome.engineIntro}</p>
        <div class="group">
          <EngineStatus compact />
        </div>
        {#if engine.install === "windows"}
          <!-- Asked once; until it is answered Luft does not ask GitHub. The Flatpak and the Linux
               packages leave updates to their package manager. -->
          <div class="updates">
            <div>
              <p class="question" id="update-question">{m.welcome.updates.question}</p>
              <p class="hint">{m.welcome.updates.hint}</p>
            </div>
            <Choice
              inline
              label={m.welcome.updates.question}
              options={[{ value: "yes", label: m.welcome.updates.yes }, { value: "no", label: m.welcome.updates.no }]}
              value={settings.value.updates.check === true ? "yes" : settings.value.updates.check === false ? "no" : undefined}
              onchange={(v) => void update.consent(v === "yes")}
            />
          </div>
        {/if}
      {/if}
    </div>
  </div>

  <div class="foot">
    {#if step > 1}<button class="btn md ghost back" onclick={() => go(step - 1)}>{m.welcome.back}</button>{:else}<span></span>{/if}
    <div class="dots" role="img" aria-label={`${m.welcome.progress}: ${fmt(m.welcome.step, { n: step, total: TOTAL })}`}>
      {#each { length: TOTAL } as _, i (i)}<i class:done={i + 1 < step} class:on={i + 1 === step}></i>{/each}
    </div>
    <button class="btn md primary next" onclick={next}>{step === TOTAL ? m.welcome.start : m.welcome.next}</button>
  </div>
</section>

<style>
  .setup {
    height: 100%;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    background: var(--bg);
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-5) var(--space-8) 0;
  }
  .setup-brand {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-weight: var(--weight-heavy);
    font-size: var(--text-lg);
  }
  .skip {
    font-size: var(--text-md);
  }
  /* The step sits a little above the middle of the free space, so no large gap stays below it;
     a step taller than the space scrolls rather than being cut. */
  .body {
    min-height: 0;
    overflow-y: auto;
    display: grid;
    align-content: center;
    padding: var(--space-4) var(--space-8) var(--space-10);
  }
  .column {
    width: 100%;
    max-width: 640px;
    margin: 0 auto;
  }
  .count {
    font-size: var(--text-xs);
    font-weight: var(--weight-bold);
    letter-spacing: var(--tracking-caps);
    text-transform: uppercase;
    color: var(--faint);
  }
  h1 {
    margin-top: var(--space-2);
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-display);
    letter-spacing: var(--tracking-display);
    outline: none;
  }
  .intro {
    color: var(--text-2);
    margin-top: var(--space-2);
    max-width: 58ch;
  }
  .group {
    margin-top: var(--space-5);
  }
  .note {
    color: var(--muted);
    font-size: var(--text-md);
    margin-top: var(--space-5);
    max-width: 58ch;
  }
  /* The chosen coach's sample, under the cards: the coach's words, as in the review. */
  .sample {
    margin-top: var(--space-4);
    padding: var(--space-3) var(--space-4);
    background: var(--raised);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-lg);
  }
  .sample-label {
    display: block;
    font-size: var(--text-xs);
    font-weight: var(--weight-bold);
    letter-spacing: var(--tracking-caps);
    text-transform: uppercase;
    color: var(--accent-text);
  }
  .sample-text {
    margin-top: var(--space-2);
    font: var(--weight-regular) var(--text-base) / 1.5 var(--font-ui);
    color: var(--text);
  }
  .updates {
    display: flex;
    align-items: flex-start;
    gap: var(--space-6);
    margin-top: var(--space-5);
  }
  .question {
    font-weight: var(--weight-semibold);
  }
  .hint {
    color: var(--muted);
    font-size: var(--text-md);
    margin-top: var(--space-1);
    max-width: 46ch;
  }
  .foot {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: var(--space-4) var(--space-8) var(--space-5);
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .back {
    justify-self: start;
  }
  .next {
    justify-self: end;
  }
  .dots {
    display: flex;
    gap: 10px;
  }
  .dots i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--line-strong);
  }
  .dots i.done {
    background: var(--accent-text);
    opacity: 0.5;
  }
  .dots i.on {
    width: 22px;
    border-radius: 4px;
    background: var(--accent-text);
  }
</style>
