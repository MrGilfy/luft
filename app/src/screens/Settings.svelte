<script lang="ts">
  // Settings by category (review before the release, 2026-12-09): the categories on the left,
  // the chosen one on the right, like GNOME Settings; the choice is remembered. The search above
  // the list finds a single setting and jumps to it.
  import { Search } from "@lucide/svelte";
  import { onMount, tick } from "svelte";
  import AccountField from "../components/AccountField.svelte";
  import EndgameTables from "../components/EndgameTables.svelte";
  import EngineStatus from "../components/EngineStatus.svelte";
  import FilePath from "../components/FilePath.svelte";
  import LichessDb from "../components/LichessDb.svelte";
  import { engine } from "../lib/engine.svelte";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type AppInfo, type StartScreen, type Theme, type Voice } from "../lib/ipc";
  import { settings } from "../lib/settings.svelte";
  import { SOUNDS, sounds } from "../lib/sound";
  import { app, SETTINGS_SECTIONS, type SettingsSection } from "../lib/app.svelte";
  import { scrollEdge } from "../lib/scrollEdge";
  import { update } from "../lib/update.svelte";

  let info = $state<AppInfo | null>(null);
  // The backend's count once it is there: WebKit's navigator.hardwareConcurrency stops at 8.
  const cores = $derived(info?.cores ?? (typeof navigator !== "undefined" ? navigator.hardwareConcurrency || 1 : 1));
  const hashSizes = [64, 128, 256, 512, 1024, 2048, 4096];
  const engineInfo = $derived(engine.status.state === "ok" ? engine.status.info : null);
  const maxThreads = $derived(Math.min(cores, engineInfo?.max_threads ?? cores));
  const hashChoices = $derived(hashSizes.filter((mb) => mb <= (engineInfo?.max_hash_mb ?? Infinity)));

  onMount(() => {
    if (engine.status.state === "idle") void engine.check();
    void ipc.appInfo().then((i) => (info = i));
  });

  const depths = ["fast", "standard", "deep"] as const;
  const puzzleNodes = [2_000_000, 4_000_000, 8_000_000, 16_000_000] as const;
  const autos = ["off", "new", "all"] as const;
  const limitKeys = ["excellent", "good", "inaccuracy", "mistake"] as const;

  function setLimit(key: (typeof limitKeys)[number], value: number) {
    if (!Number.isFinite(value)) return;
    void settings.update((s) => (s.analysis.limits[key] = Math.min(Math.max(value, 0), 1)));
  }

  function setProcesses(value: number) {
    if (!Number.isFinite(value)) return;
    const processes = Math.round(Math.min(Math.max(value, 1), cores));
    void settings.update((s) => (s.analysis.processes = processes));
  }

  function setThreads(value: number) {
    if (!Number.isFinite(value)) return;
    const threads = Math.round(Math.min(Math.max(value, 1), maxThreads));
    void settings.update((s) => (s.engine.threads = threads));
  }

  const starts: { value: StartScreen; label: string }[] = [
    { value: "play-chesscom", label: m.settings.startChesscom },
    { value: "play-lichess", label: m.settings.startLichess },
    { value: "last", label: m.settings.startLast },
  ];
  const themes: { value: Theme; label: string }[] = [
    { value: "system", label: m.settings.themeSystem },
    { value: "light", label: m.settings.themeLight },
    { value: "dark", label: m.settings.themeDark },
  ];
  const voices: { value: Voice; label: string }[] = [
    { value: "standard", label: m.coaches.standard },
    { value: "burl", label: m.coaches.burl.name },
  ];
  const ui = $derived(settings.value.ui);
  const sound = $derived(settings.value.sound);

  const section = $derived(app.settingsSection);
  const titles: Record<SettingsSection, string> = {
    accounts: m.accounts.title,
    games: m.importSettings.title,
    engine: m.engine.title,
    analysis: m.analysisSettings.title,
    review: m.coaches.settingsTitle,
    puzzles: m.puzzleSettings.title,
    openings: m.openingSettings.title,
    endgames: m.endgameTables.title,
    appearance: m.settings.appearance,
    sound: m.settings.sound,
    data: m.about.title,
  };

  /** What the search finds: each setting's label, with its hint and category as extra words. */
  type Entry = { section: SettingsSection; id: string; label: string; words: string };
  const entry = (section: SettingsSection, id: string, label: string, ...more: string[]): Entry => ({
    section, id, label, words: [titles[section], label, ...more].join(" ").toLowerCase(),
  });
  const index: Entry[] = [
    entry("accounts", "accounts-fields", m.accounts.title, m.accounts.intro, m.sites.chesscom, m.sites.lichess),
    entry("games", "sync-on-start", m.importSettings.syncOnStart, m.importSettings.syncOnStartHint),
    entry("games", "my-names", m.importSettings.myNames, m.importSettings.myNamesHint),
    entry("engine", "engine-status", m.engine.title, m.engine.intro, "Stockfish UCI"),
    entry("engine", "threads", m.engine.threads, m.engine.threadsSub),
    entry("engine", "hash-label", m.engine.hash),
    entry("analysis", "auto-label", m.analysisSettings.auto, m.analysisSettings.autoHint),
    entry("analysis", "depth-label", m.analysisSettings.depth, m.analysisSettings.depthHint),
    entry("analysis", "puzzle-nodes-label", m.analysisSettings.puzzleCheck, m.analysisSettings.puzzleCheckHint),
    entry("analysis", "processes", m.engine.processes, m.engine.processesHint),
    entry("analysis", "limits", m.analysisSettings.limits, m.analysisSettings.limitsHint),
    entry("review", "voice-label", m.coaches.voice, m.coaches.voiceHint, m.coaches.burl.name),
    entry("puzzles", "repeat-own", m.puzzleSettings.repeatOwn, m.puzzleSettings.repeatOwnHint),
    entry("puzzles", "lichess-puzzles", m.lichessDb.title, m.lichessDb.intro),
    entry("openings", "play-on", m.openingSettings.playOn, m.openingSettings.playOnHint),
    entry("endgames", "endgame-tables", m.endgameTables.title, m.endgameTables.intro, "Syzygy"),
    entry("endgames", "lichess-tablebase", m.endgameTables.api, m.endgameTables.apiHint),
    entry("appearance", "theme-label", m.settings.theme, m.settings.themeSystem, m.settings.themeLight, m.settings.themeDark),
    entry("appearance", "start-label", m.settings.start, m.settings.startHint),
    entry("appearance", "font-size", m.settings.fontSize),
    entry("appearance", "kbd-hints", m.settings.keyboardHints),
    entry("sound", "sound-on", m.settings.soundOn, m.settings.soundHint),
    entry("sound", "volume", m.settings.volume),
    entry("sound", "sound-test-label", m.settings.soundTest),
    entry("data", "update-check", m.update.check, m.update.checkHint),
    entry("data", "data-dirs", m.about.title, m.about.local, m.about.configDir, m.about.dataDir, m.about.version),
  ];
  let query = $state("");
  const hits = $derived.by(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    // The update switch exists only on Windows.
    const shown = index.filter((e) => e.id !== "update-check" || engine.install === "windows");
    return words.length ? shown.filter((e) => words.every((w) => e.words.includes(w))) : [];
  });

  let scroller = $state<HTMLElement>();
  let flashTimer = 0;
  /** Opens a setting's category and brings it into view, marked for a moment. */
  async function jump(e: Entry) {
    app.showSettings(e.section, false);
    query = "";
    await tick();
    const target = document.getElementById(e.id);
    if (!target) return;
    target.scrollIntoView({ block: "center" });
    const row = target.closest<HTMLElement>(".row, .names, .coach-card, [id]") ?? target;
    row.classList.add("st-flash");
    clearTimeout(flashTimer);
    flashTimer = window.setTimeout(() => row.classList.remove("st-flash"), 1400);
    const control = row.querySelector<HTMLElement>("input, button, select");
    control?.focus({ preventScroll: true });
  }
  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter" && hits.length) void jump(hits[0]);
    if (e.key === "Escape") query = "";
  }
  /** Shows a category from its top. */
  function choose(c: SettingsSection) {
    app.showSettings(c, false);
    if (scroller) scroller.scrollTop = 0;
  }
  /** ↑ / ↓ move through the categories. */
  function onCatKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const list = e.currentTarget as HTMLElement;
    const i = SETTINGS_SECTIONS.indexOf(section) + (e.key === "ArrowDown" ? 1 : -1);
    choose(SETTINGS_SECTIONS[(i + SETTINGS_SECTIONS.length) % SETTINGS_SECTIONS.length]);
    void tick().then(() => list.querySelector<HTMLElement>("[aria-current]")?.focus());
  }
</script>

<section class="settings" aria-label={m.settings.title}>
  <aside class="st-side" aria-label={m.settings.categories}>
    <h1>{m.settings.title}</h1>
    <label class="search st-search">
      <Search aria-hidden="true" />
      <input class="field" type="search" placeholder={m.settings.search} aria-label={m.settings.search} bind:value={query} onkeydown={onSearchKey} />
    </label>
    {#if query.trim()}
      {#if hits.length}
        <ul class="st-results" aria-label={m.settings.results}>
          {#each hits as h (h.id)}
            <li><button onclick={() => jump(h)}><span class="st-over">{titles[h.section]}</span>{h.label}</button></li>
          {/each}
        </ul>
      {:else}
        <p class="st-none">{fmt(m.settings.noResults, { q: query.trim() })}</p>
      {/if}
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ul class="st-cats" onkeydown={onCatKey}>
        {#each SETTINGS_SECTIONS as c (c)}
          <li class:st-gap={c === "appearance" || c === "data"}>
            <button aria-current={section === c ? "true" : undefined} onclick={() => choose(c)}>{titles[c]}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </aside>

  <div class="st-scroll" bind:this={scroller} use:scrollEdge>
    <div class="st-body">
      <h2 class="st-title">{titles[section]}</h2>
      {#if section === "accounts"}
      <p class="intro">{m.accounts.intro}</p>
      <div id="accounts-fields">
        <AccountField platform="chesscom" />
        <AccountField platform="lichess" />
      </div>

      {:else if section === "games"}
      <div class="row">
        <label for="sync-on-start">
          {m.importSettings.syncOnStart}
          <span class="sub">{m.importSettings.syncOnStartHint}</span>
        </label>
        <input
          id="sync-on-start"
          type="checkbox"
          checked={settings.value.import.sync_on_start}
          onchange={(e) => settings.update((s) => (s.import.sync_on_start = e.currentTarget.checked))}
        />
      </div>
      <div class="names" id="my-names">
        <span>{m.importSettings.myNames}<span class="sub">{m.importSettings.myNamesHint}</span></span>
        {#if settings.value.import.my_names.length === 0}
          <p class="hint">{m.importSettings.myNamesNone}</p>
        {:else}
          <ul>
            {#each settings.value.import.my_names as name (name)}
              <li>
                <span>{name}</span>
                <button
                  class="btn sm ghost"
                  aria-label={fmt(m.importSettings.removeName, { name })}
                  onclick={() => settings.update((s) => (s.import.my_names = s.import.my_names.filter((n) => n !== name)))}
                >{m.importSettings.remove}</button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      {:else if section === "engine"}
      <p class="intro">{m.engine.intro}</p>
      <div id="engine-status"><EngineStatus /></div>

      <div class="row">
        <label for="threads">{m.engine.threads}<span class="sub">{m.engine.threadsSub}</span></label>
        <div class="range">
          <input
            id="threads"
            class="field num"
            type="number"
            min="1"
            max={maxThreads}
            value={settings.value.engine.threads}
            onchange={(e) => setThreads(e.currentTarget.valueAsNumber)}
          />
          <span class="hint">{fmt(m.engine.threadsHint, { cores })}</span>
        </div>
      </div>

      <div class="row">
        <span id="hash-label">{m.engine.hash}</span>
        <div class="seg sm" role="group" aria-labelledby="hash-label">
          {#each hashChoices as mb (mb)}
            <button
              class="num"
              aria-pressed={settings.value.engine.hash_mb === mb}
              onclick={() => settings.update((s) => (s.engine.hash_mb = mb))}
            >{fmt(m.engine.hashValue, { mb })}</button>
          {/each}
        </div>
      </div>

      {:else if section === "analysis"}
      <p class="intro">{m.analysisSettings.intro}</p>
      <div class="row">
        <span id="auto-label">{m.analysisSettings.auto}<span class="sub">{m.analysisSettings.autoNotes[settings.value.analysis.auto]} {m.analysisSettings.autoHint}</span></span>
        <div class="seg sm" role="group" aria-labelledby="auto-label">
          {#each autos as a (a)}
            <button aria-pressed={settings.value.analysis.auto === a} onclick={() => settings.update((s) => (s.analysis.auto = a))}>{m.analysisSettings.autos[a]}</button>
          {/each}
        </div>
      </div>
      <div class="row">
        <span id="depth-label">{m.analysisSettings.depth}<span class="sub">{m.analysisSettings.depthHint}</span></span>
        <div class="seg sm" role="group" aria-labelledby="depth-label">
          {#each depths as d (d)}
            <button aria-pressed={settings.value.analysis.depth === d} onclick={() => settings.update((s) => (s.analysis.depth = d))}>{m.analysisSettings.depths[d]}</button>
          {/each}
        </div>
      </div>
      <div class="row">
        <span id="puzzle-nodes-label">{m.analysisSettings.puzzleCheck}<span class="sub">{m.analysisSettings.puzzleCheckHint}</span></span>
        <div class="seg sm" role="group" aria-labelledby="puzzle-nodes-label">
          {#each puzzleNodes as n (n)}
            <button aria-pressed={settings.value.analysis.puzzle_nodes === n} onclick={() => settings.update((s) => (s.analysis.puzzle_nodes = n))}>{fmt(m.analysisSettings.nodesValue, { n: n / 1_000_000 })}</button>
          {/each}
        </div>
      </div>
      <div class="row">
        <label for="processes">
          {m.engine.processes}
          <span class="sub">{m.engine.processesHint}</span>
        </label>
        <div class="range">
          <input
            id="processes"
            class="field num"
            type="number"
            min="1"
            max={cores}
            value={settings.value.analysis.processes}
            onchange={(e) => setProcesses(e.currentTarget.valueAsNumber)}
          />
          <span class="hint">{fmt(m.engine.threadsHint, { cores })}</span>
        </div>
      </div>

      <div class="row limits" id="limits">
        <span>{m.analysisSettings.limits}<span class="sub">{m.analysisSettings.limitsHint}</span></span>
        <div class="limit-fields">
          {#each limitKeys as k (k)}
            <label>
              <span>{m.classes[k]}</span>
              <input
                class="field num"
                type="number"
                min="0"
                max="1"
                step="0.01"
                value={settings.value.analysis.limits[k]}
                onchange={(e) => setLimit(k, e.currentTarget.valueAsNumber)}
              />
            </label>
          {/each}
          <button class="link-btn" onclick={() => settings.update((s) => (s.analysis.limits = { excellent: 0.02, good: 0.05, inaccuracy: 0.1, mistake: 0.2 }))}>{m.analysisSettings.reset}</button>
        </div>
      </div>

      {:else if section === "review"}
      <div class="row">
        <span id="voice-label">{m.coaches.voice}<span class="sub">{m.coaches.voiceHint}</span></span>
        <div class="seg sm" role="group" aria-labelledby="voice-label">
          {#each voices as v (v.value)}
            <button aria-pressed={settings.value.review.voice === v.value} onclick={() => settings.update((s) => (s.review.voice = v.value))}>{v.label}</button>
          {/each}
        </div>
      </div>
      <div class="coach-card">
        <span class="coach-portrait"><img src="{import.meta.env.BASE_URL}coaches/burl.svg" alt={m.coaches.burl.portrait} draggable="false" /></span>
        <div>
          <h3 class="coach-card-name">{m.coaches.burl.name}</h3>
          <p class="coach-card-desc">{m.coaches.burl.description}</p>
          <p class="coach-card-sample">“{m.coaches.burl.sample}”</p>
        </div>
      </div>

      {:else if section === "puzzles"}
      <div class="row">
        <label for="repeat-own">
          {m.puzzleSettings.repeatOwn}
          <span class="sub">{m.puzzleSettings.repeatOwnHint}</span>
        </label>
        <input
          id="repeat-own"
          type="checkbox"
          checked={settings.value.puzzles.repeat_own}
          onchange={(e) => settings.update((s) => (s.puzzles.repeat_own = e.currentTarget.checked))}
        />
      </div>

      <h3 class="label st-sub" id="lichess-puzzles">{m.lichessDb.title}</h3>
      <p class="intro">{m.lichessDb.intro}</p>
      <LichessDb />

      {:else if section === "openings"}
      <div class="row">
        <label for="play-on">
          {m.openingSettings.playOn}
          <span class="sub">{m.openingSettings.playOnHint}</span>
        </label>
        <input
          id="play-on"
          type="checkbox"
          checked={settings.value.openings.play_on}
          onchange={(e) => settings.update((s) => (s.openings.play_on = e.currentTarget.checked))}
        />
      </div>

      {:else if section === "endgames"}
      <p class="intro">{m.endgameTables.intro}</p>
      <EndgameTables />
      <div class="row">
        <label for="lichess-tablebase">
          {m.endgameTables.api}
          <span class="sub">{m.endgameTables.apiHint}</span>
        </label>
        <input
          id="lichess-tablebase"
          type="checkbox"
          checked={settings.value.endgames.lichess_api}
          onchange={(e) => settings.update((s) => (s.endgames.lichess_api = e.currentTarget.checked))}
        />
      </div>

      {:else if section === "appearance"}

      <div class="row">
        <span id="theme-label">{m.settings.theme}</span>
        <div class="seg" role="group" aria-labelledby="theme-label">
          {#each themes as t (t.value)}
            <button aria-pressed={ui.theme === t.value} onclick={() => settings.setTheme(t.value)}>{t.label}</button>
          {/each}
        </div>
      </div>

      <div class="row">
        <span id="start-label">{m.settings.start}<span class="sub">{m.settings.startHint}</span></span>
        <div class="seg" role="group" aria-labelledby="start-label">
          {#each starts as t (t.value)}
            <button aria-pressed={ui.start === t.value} onclick={() => settings.update((s) => (s.ui.start = t.value))}>{t.label}</button>
          {/each}
        </div>
      </div>

      <div class="row">
        <label for="font-size">{m.settings.fontSize}</label>
        <div class="range">
          <input
            id="font-size"
            type="range"
            min="13"
            max="20"
            step="1"
            value={ui.font_size}
            oninput={(e) => settings.update((s) => (s.ui.font_size = Number(e.currentTarget.value)))}
          />
          <span class="num">{fmt(m.settings.fontSizeValue, { size: ui.font_size })}</span>
        </div>
      </div>

      <div class="row">
        <label for="kbd-hints">{m.settings.keyboardHints}</label>
        <input
          id="kbd-hints"
          type="checkbox"
          checked={ui.keyboard_hints}
          onchange={(e) => settings.update((s) => (s.ui.keyboard_hints = e.currentTarget.checked))}
        />
      </div>
      <p class="later">{m.settings.moreLater}</p>

      {:else if section === "sound"}

      <div class="row">
        <label for="sound-on">{m.settings.soundOn}<span class="sub">{m.settings.soundHint}</span></label>
        <input
          id="sound-on"
          type="checkbox"
          checked={sound.enabled}
          onchange={(e) => settings.update((s) => (s.sound.enabled = e.currentTarget.checked))}
        />
      </div>

      <div class="row">
        <label for="volume">{m.settings.volume}</label>
        <div class="range">
          <input
            id="volume"
            type="range"
            min="0"
            max="100"
            step="5"
            value={sound.volume}
            oninput={(e) => settings.update((s) => (s.sound.volume = Number(e.currentTarget.value)))}
            onchange={() => sounds.play("move", true)}
          />
          <span class="num vol">{fmt(m.settings.volumeValue, { volume: sound.volume })}</span>
        </div>
      </div>

      <div class="row sound-test">
        <span id="sound-test-label">{m.settings.soundTest}</span>
        <div class="sound-list" role="group" aria-labelledby="sound-test-label">
          {#each SOUNDS as id (id)}
            <button class="btn md" onclick={() => sounds.play(id, true)}>{m.settings.sounds[id]}</button>
          {/each}
        </div>
      </div>

      {:else if section === "data"}
      <p class="intro">{m.about.local}</p>
      {#if info?.install === "windows"}
        <!-- The Flatpak and the Linux packages leave updates to their package manager. -->
        <div class="row long" id="update-check">
          <label for="update-check-on">{m.update.check}<span class="sub">{m.update.checkHint}</span></label>
          <input
            id="update-check-on"
            type="checkbox"
            checked={settings.value.updates.check === true}
            onchange={(e) => void update.consent(e.currentTarget.checked)}
          />
        </div>
      {/if}
      {#if info}
        <dl id="data-dirs">
          <dt>{m.about.configDir}</dt><dd><FilePath path={info.config_dir} /></dd>
          <dt>{m.about.dataDir}</dt><dd><FilePath path={info.data_dir} /></dd>
          <dt>{m.about.version}</dt>
          <dd>
            <span class="num">{info.version}</span>
            {#if update.available}
              <!-- Also after the sidebar's hint was closed. -->
              <span class="avail">{fmt(m.update.versionAvailable, { version: update.available.version })} <button class="link-btn" title={m.update.releaseTip} onclick={() => update.open()}>{m.update.releasePage}</button></span>
            {/if}
          </dd>
        </dl>
      {/if}

      {/if}

      {#if settings.error}
        <p class="error" role="alert">{fmt(m.settings.saveFailed, { error: settings.error })}</p>
      {/if}
    </div>
  </div>
</section>

<style>
  /* The category list on the left, the chosen category on the right (review before the release). */
  .settings {
    height: 100%;
    display: grid;
    grid-template-columns: 15.5rem minmax(0, 1fr);
    overflow: hidden;
  }
  .st-side {
    border-right: 1px solid var(--line);
    padding: var(--space-8) var(--space-4) var(--space-6);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    overflow-y: auto;
    min-height: 0;
  }
  h1 {
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-display);
    letter-spacing: var(--tracking-display);
    padding: 0 var(--space-3);
  }
  .st-search {
    flex: none;
    max-width: none;
  }
  .st-cats,
  .st-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  .st-cats .st-gap {
    margin-top: var(--space-4);
  }
  .st-cats button,
  .st-results button {
    width: 100%;
    text-align: left;
    border: 0;
    background: none;
    cursor: pointer;
    padding: 9px var(--space-3);
    border-radius: var(--radius-sm);
    font: var(--weight-semibold) var(--text-base) / 1.25 var(--font-ui);
    color: var(--muted);
  }
  .st-cats button:hover,
  .st-results button:hover {
    background: var(--raised);
    color: var(--text);
  }
  .st-cats button[aria-current="true"] {
    background: var(--accent-soft);
    color: var(--text);
    box-shadow: inset 3px 0 0 var(--accent-text);
  }
  .st-cats button:focus-visible,
  .st-results button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .st-results button {
    display: grid;
    gap: 1px;
    color: var(--text-2);
  }
  .st-over {
    color: var(--faint);
    font-size: var(--text-xs);
    font-weight: var(--weight-semibold);
  }
  .st-none {
    padding: 0 var(--space-3);
    color: var(--muted);
    font-size: var(--text-md);
  }
  /* The right pane scrolls as a whole, so its scrollbar sits at the window's right edge; the
     content is centered at a readable width. */
  .st-scroll {
    overflow-y: auto;
    min-height: 0;
  }
  .st-body {
    max-width: 760px;
    margin: 0 auto;
    padding: var(--space-8) var(--space-8) var(--space-12);
  }
  .st-title {
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-display);
    letter-spacing: var(--tracking-display);
    margin-bottom: var(--space-3);
  }
  .st-sub {
    margin: var(--space-10) 0 var(--space-3);
  }
  :global(.st-flash) {
    animation: st-flash 1.4s var(--ease-out);
  }
  @keyframes st-flash {
    from { background: var(--accent-soft); }
    to { background: transparent; }
  }
  @media (prefers-reduced-motion: reduce) {
    :global(.st-flash) { animation: none; outline: 2px solid var(--focus-ring); }
  }
  .intro {
    color: var(--muted);
    font-size: var(--text-md);
    max-width: 60ch;
    margin-bottom: var(--space-2);
  }
  .hint {
    color: var(--muted);
    font-size: var(--text-md);
  }
  dl {
    display: grid;
    grid-template-columns: 10rem 1fr;
    gap: var(--space-2) var(--space-4);
    margin-top: var(--space-3);
  }
  dt {
    color: var(--muted);
  }
  dd {
    overflow-wrap: anywhere;
    user-select: text;
  }
  .avail {
    display: block;
    color: var(--muted);
  }
  .avail .link-btn {
    font-size: inherit;
  }
  /* At large text in a narrow window a control moves below its label rather than past the edge. */
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-6);
    min-height: var(--control-lg);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--line);
  }
  .row > :global(.seg) {
    flex-wrap: wrap;
    max-width: 100%;
  }
  /* A label with a long hint wraps beside its control instead of pushing it below. */
  .row.long > label {
    flex: 1 1 18rem;
  }
  .range {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  input[type="range"] {
    width: 200px;
    accent-color: var(--accent);
  }
  .sound-test {
    align-items: flex-start;
    padding: var(--space-3) 0;
  }
  .sound-list {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
    flex: 1;
  }
  .vol {
    min-width: 3.5em;
    text-align: right;
  }
  .sub {
    display: block;
    color: var(--muted);
    font-size: var(--text-md);
  }
  .limit-fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
    justify-content: flex-end;
  }
  .limit-fields label {
    display: grid;
    gap: 4px;
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .limit-fields .field.num {
    width: 76px;
  }
  .row.limits {
    align-items: flex-start;
    padding: var(--space-3) 0;
  }
  .names {
    padding: var(--space-3) 0;
    border-bottom: 1px solid var(--line);
  }
  .names ul {
    list-style: none;
    margin: var(--space-3) 0 0;
    padding: 0;
  }
  .names li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-1) 0;
  }
  .names .hint {
    margin-top: var(--space-2);
  }
  .error {
    color: var(--status-error);
    margin-top: var(--space-4);
  }
  .later {
    color: var(--muted);
    margin-top: var(--space-6);
  }
  .coach-card {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-5);
    align-items: start;
    padding: var(--space-5) 0 var(--space-2);
  }
  .coach-card-name {
    font: var(--weight-semibold) var(--text-xl) / 1.2 var(--font-display);
  }
  .coach-card-desc {
    margin-top: var(--space-2);
    color: var(--muted);
    font-size: var(--text-md);
    max-width: 56ch;
  }
  /* His sample sentence as he says it in the review (design system: Coach, --coach-words). */
  .coach-card-sample {
    margin-top: var(--space-3);
    color: var(--text);
    font: var(--coach-words);
    max-width: 56ch;
  }
</style>
