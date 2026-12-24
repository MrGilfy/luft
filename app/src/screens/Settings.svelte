<script lang="ts">
  // Settings by category (review before the release, 2026-12-09): the categories on the left,
  // the chosen one on the right, like GNOME Settings; the choice is remembered. The search above
  // the list finds a single setting and jumps to it.
  import CoachChoice from "../components/CoachChoice.svelte";
  import Choice from "../components/Choice.svelte";
  import { Search } from "@lucide/svelte";
  import { onMount, tick } from "svelte";
  import AccountField from "../components/AccountField.svelte";
  import EndgameTables from "../components/EndgameTables.svelte";
  import EngineStatus from "../components/EngineStatus.svelte";
  import FilePath from "../components/FilePath.svelte";
  import LichessDb from "../components/LichessDb.svelte";
  import ExplorerData from "../components/ExplorerData.svelte";
  import { BANDS } from "../lib/explorer";
  import { engine } from "../lib/engine.svelte";
  import { fmt, m } from "../lib/i18n";
  import { ipc, type AppInfo, type StartScreen, type Theme } from "../lib/ipc";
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
    entry("review", "voice-label", m.coaches.coach, m.coaches.coachHint, `${m.coaches.burl.name} ${m.coaches.mila.name} ${m.coaches.none.name}`),
    entry("review", "best-move", m.coaches.bestMove.label, m.coaches.bestMove.hint, m.coaches.bestMove.click, m.coaches.bestMove.now),
    entry("puzzles", "repeat-own", m.puzzleSettings.repeatOwn, m.puzzleSettings.repeatOwnHint),
    entry("puzzles", "lichess-puzzles", m.lichessDb.title, m.lichessDb.intro),
    entry("openings", "play-on", m.openingSettings.playOn, m.openingSettings.playOnHint),
    entry("openings", "explorer-data", m.explorer.data, m.explorer.intro),
    entry("openings", "explorer-band", m.explorer.band, m.explorer.bandHint, ...Object.values(m.explorer.bands)),
    entry("openings", "explorer-speed", m.explorer.speed, m.explorer.speedHint, m.explorer.speeds.blitz, m.explorer.speeds.rapid),
    entry("endgames", "endgame-tables", m.endgameTables.title, m.endgameTables.intro, "Syzygy"),
    entry("endgames", "lichess-tablebase", m.endgameTables.api, m.endgameTables.apiHint),
    entry("appearance", "theme-label", m.settings.theme, m.settings.themeSystem, m.settings.themeLight, m.settings.themeDark),
    entry("appearance", "start-label", m.settings.start, m.settings.startHint),
    entry("appearance", "font-size", m.settings.fontSize),
    entry("appearance", "kbd-hints", m.settings.keyboardHints),
    entry("sound", "sound-on", m.settings.soundOn, m.settings.soundHint),
    entry("sound", "volume", m.settings.volume),
    entry("sound", "sound-test-label", m.settings.soundTest),
    entry("sound", "no-sound", m.settings.noSound, m.settings.noSoundHelp),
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
    const row = target.closest<HTMLElement>(".row, .names, .coach-choice, [id]") ?? target;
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

      <div class="row choice-row">
        <span>{m.engine.hash}</span>
        <Choice label={m.engine.hash} options={hashChoices.map((mb) => ({ value: String(mb), label: mb >= 1024 ? fmt(m.engine.hashValueGb, { gb: mb / 1024 }) : fmt(m.engine.hashValue, { mb }) }))} value={String(settings.value.engine.hash_mb)} onchange={(v) => settings.update((s) => (s.engine.hash_mb = Number(v)))} />
      </div>

      {:else if section === "analysis"}
      <p class="intro">{m.analysisSettings.intro}</p>
      <div class="row choice-row">
        <span>{m.analysisSettings.auto}<span class="sub">{m.analysisSettings.autoNotes[settings.value.analysis.auto]} {m.analysisSettings.autoHint}</span></span>
        <Choice label={m.analysisSettings.auto} options={autos.map((a) => ({ value: a, label: m.analysisSettings.autos[a] }))} value={settings.value.analysis.auto} onchange={(a) => settings.update((s) => (s.analysis.auto = a))} />
      </div>
      <div class="row choice-row">
        <span>{m.analysisSettings.depth}<span class="sub">{m.analysisSettings.depthHint}</span></span>
        <Choice label={m.analysisSettings.depth} options={depths.map((d) => ({ value: d, label: m.analysisSettings.depths[d] }))} value={settings.value.analysis.depth} onchange={(d) => settings.update((s) => (s.analysis.depth = d))} />
      </div>
      <div class="row choice-row">
        <span>{m.analysisSettings.puzzleCheck}<span class="sub">{m.analysisSettings.puzzleCheckHint}</span></span>
        <Choice label={m.analysisSettings.puzzleCheck} options={puzzleNodes.map((n) => ({ value: String(n), label: fmt(m.analysisSettings.nodesValue, { n: n / 1_000_000 }) }))} value={String(settings.value.analysis.puzzle_nodes)} onchange={(v) => settings.update((s) => (s.analysis.puzzle_nodes = Number(v) as (typeof puzzleNodes)[number]))} />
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
      <div class="row coach-row">
        <span id="voice-label">{m.coaches.coach}<span class="sub">{m.coaches.coachHint}</span></span>
      </div>
      <CoachChoice labelledby="voice-label" />
      <div class="row choice-row after-cards">
        <span id="best-move">{m.coaches.bestMove.label}<span class="sub">{m.coaches.bestMove.hint}</span></span>
        <Choice label={m.coaches.bestMove.label} options={(["click", "now"] as const).map((v) => ({ value: v, label: m.coaches.bestMove[v] }))} value={settings.value.review.best_move ?? "click"} onchange={(v) => settings.update((s) => (s.review.best_move = v))} />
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

      <h3 class="label st-sub" id="explorer-data">{m.explorer.data}</h3>
      <p class="intro">{m.explorer.intro}</p>
      <ExplorerData />
      <div class="row choice-row">
        <span>{m.explorer.band}<span class="sub">{m.explorer.bandHint}</span></span>
        <Choice label={m.explorer.band} options={BANDS.map((b) => ({ value: b, label: m.explorer.bands[b] }))} value={settings.value.openings.explorer_band ?? undefined} onchange={(b) => settings.update((s) => (s.openings.explorer_band = b))} />
      </div>
      <div class="row choice-row">
        <span>{m.explorer.speed}<span class="sub">{m.explorer.speedHint}</span></span>
        <Choice label={m.explorer.speed} options={(["blitz", "rapid"] as const).map((sp) => ({ value: sp, label: m.explorer.speeds[sp] }))} value={settings.value.openings.explorer_speed ?? "rapid"} onchange={(sp) => settings.update((s) => (s.openings.explorer_speed = sp))} />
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

      <div class="row choice-row">
        <span>{m.settings.theme}</span>
        <Choice label={m.settings.theme} options={themes} value={ui.theme} onchange={(t) => settings.setTheme(t)} />
      </div>

      <div class="row choice-row">
        <span>{m.settings.start}<span class="sub">{m.settings.startHint}</span></span>
        <Choice label={m.settings.start} options={starts} value={ui.start} onchange={(t) => settings.update((s) => (s.ui.start = t))} />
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
            <button class="btn sm" onclick={() => sounds.play(id, true)}>{m.settings.sounds[id]}</button>
          {/each}
        </div>
      </div>
      <div class="row" id="no-sound"><span>{m.settings.noSound}<span class="sub">{m.settings.noSoundHelp}</span></span></div>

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
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-ui);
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
     content stands at the left at a readable width, beside the categories. */
  .st-scroll {
    overflow-y: auto;
    min-height: 0;
  }
  .st-body {
    max-width: calc(720px + 2 * var(--space-8));
    margin: 0;
    padding: var(--space-8) var(--space-8) var(--space-12);
  }
  .st-title {
    font: var(--weight-semibold) var(--text-2xl) / var(--leading-tight) var(--font-ui);
    margin-bottom: var(--space-3);
  }
  .st-sub {
    font: var(--weight-semibold) var(--text-lg) / var(--leading-tight) var(--font-ui);
    color: var(--text);
    margin: var(--space-10) 0 var(--space-2);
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
  /* A choice as in the other choice rows: the label (and its hint) in a column
     on the left, the options over the rest of the width, label and option text on one baseline. */
  .row.choice-row {
    display: grid;
    grid-template-columns: minmax(9rem, 15rem) minmax(0, 1fr);
    align-items: baseline;
    column-gap: var(--space-6);
  }
  /* With a hint: the words over the whole width, the choice below them. */
  .row.choice-row:has(.sub) {
    grid-template-columns: minmax(0, 1fr);
    padding: var(--space-3) 0;
    row-gap: var(--space-2);
  }
  /* A row below the coach's cards keeps the space the cards keep from the heading. */
  .row.after-cards {
    margin-top: var(--space-4);
    border-top: 1px solid var(--line);
  }
  /* An on/off row: the box before its label, on the height of the title's line (1lh: the row's
     line height), never below a long hint. */
  .row:has(> input[type="checkbox"]) {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: start;
    column-gap: var(--space-3);
  }
  .row:has(> input[type="checkbox"]) > input {
    font: inherit;
    line-height: inherit;
    margin-top: calc((1lh - 18px) / 2);
    order: -1;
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
    gap: var(--space-2);
    flex-basis: 100%;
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
</style>
