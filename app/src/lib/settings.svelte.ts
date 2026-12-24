// User settings: loaded from and saved to the Rust side (TOML in the config directory),
// applied to the document (theme, text size, keyboard hints).

import { ipc, type Settings, type Theme } from "./ipc";

// Mirrors the Rust defaults; only used outside the app (browser preview).
const defaults: Settings = {
  onboarded: true,
  ui: { theme: "system", start: "play-chesscom", font_size: 15, keyboard_hints: true },
  accounts: { chesscom: null, lichess: null },
  engine: { path: null, threads: 1, hash_mb: 256 },
  import: { sync_on_start: true, my_names: [] },
  analysis: { auto: "new", processes: 4, depth: "standard", limits: { excellent: 0.02, good: 0.05, inaccuracy: 0.1, mistake: 0.2 }, puzzle_nodes: 8_000_000 },
  sound: { enabled: true, volume: 70 },
  puzzles: { repeat_own: true },
  endgames: { folder: null, lichess_api: false },
  openings: { play_on: true, explorer_band: null, explorer_speed: "rapid" },
  review: { voice: "standard", best_move: "click" },
  updates: { check: null, dismissed: null },
};
const prefersLight = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: light)") : null;

class SettingsStore {
  value = $state<Settings>(structuredClone(defaults));
  error = $state<string | null>(null);

  async load() {
    try {
      const loaded = await ipc.settingsGet();
      if (loaded) this.value = loaded;
    } catch (e) {
      this.error = String(e);
    }
    this.apply();
    prefersLight?.addEventListener("change", () => this.apply());
  }

  /** Reads the settings again after the Rust side changed them (e.g. a remembered name). */
  async reload() {
    try {
      const loaded = await ipc.settingsGet();
      if (loaded) this.value = loaded;
    } catch (e) {
      this.error = String(e);
    }
  }

  async update(change: (s: Settings) => void) {
    const next = $state.snapshot(this.value) as Settings;
    change(next);
    this.value = next;
    this.apply();
    try {
      const saved = await ipc.settingsSet(next);
      if (saved) this.value = saved;
      this.error = null;
    } catch (e) {
      this.error = String(e);
    }
  }

  setTheme(theme: Theme) {
    return this.update((s) => (s.ui.theme = theme));
  }

  apply() {
    const root = document.documentElement;
    const { theme, font_size, keyboard_hints } = this.value.ui;
    root.dataset.theme = theme === "system" ? (prefersLight?.matches ? "light" : "dark") : theme;
    root.style.fontSize = `${font_size}px`;
    root.dataset.kbdHints = keyboard_hints ? "on" : "off";
  }
}

export const settings = new SettingsStore();
