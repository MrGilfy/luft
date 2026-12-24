// App-wide UI state: current screen, chosen platform, open overlays.

import { inApp, ipc, type Platform, type ReachableEvent, type StartScreen } from "./ipc";

export type Screen = "play" | "review" | "puzzles" | "openings" | "insights" | "settings";

const SCREENS: Screen[] = ["play", "review", "puzzles", "openings", "insights", "settings"];
const LAST_KEY = "luft.last";

/** The screen and play platform to open with (setting "Start screen"). Design checks in a plain
 *  browser may start on another screen: `?screen=review`. */
export function startAt(start: StartScreen, last: { screen?: unknown; platform?: unknown } | null): { screen: Screen; platform: Platform } {
  if (!inApp && import.meta.env.DEV && typeof location !== "undefined") {
    const wanted = new URLSearchParams(location.search).get("screen");
    if (wanted) return { screen: wanted as Screen, platform: "chesscom" };
  }
  if (start === "play-lichess") return { screen: "play", platform: "lichess" };
  if (start === "last" && last) {
    const platform: Platform = last.platform === "lichess" ? "lichess" : "chesscom";
    // Settings is a place to visit, not to start in.
    const screen = SCREENS.includes(last.screen as Screen) && last.screen !== "settings" ? (last.screen as Screen) : "play";
    return { screen, platform };
  }
  return { screen: "play", platform: "chesscom" };
}

function readLast(): { screen?: unknown; platform?: unknown } | null {
  try {
    const raw = localStorage.getItem(LAST_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

/** Design checks in a plain browser may open a review directly: `?screen=review&review=1`. */
function devReviewId(): number | null {
  if (!inApp && import.meta.env.DEV && typeof location !== "undefined") {
    const id = Number(new URLSearchParams(location.search).get("review"));
    if (id) return id;
  }
  return null;
}

/** The categories of Settings, in the order of its list (review before the release, 2026-12-09). */
export const SETTINGS_SECTIONS = ["accounts", "games", "engine", "analysis", "review", "puzzles", "openings", "endgames", "appearance", "sound", "data"] as const;
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];
const SECTION_KEY = "luft.settingsSection";

/** The Settings category last chosen (kept like the last screen, in the UI's local storage).
 *  Design checks in a plain browser may pick one: `?screen=settings&section=engine`. */
function readSection(): SettingsSection {
  let wanted: string | null = null;
  if (!inApp && import.meta.env.DEV && typeof location !== "undefined") wanted = new URLSearchParams(location.search).get("section");
  try {
    wanted ??= localStorage.getItem(SECTION_KEY);
  } catch {
    // Storage unavailable: the first category.
  }
  return SETTINGS_SECTIONS.includes(wanted as SettingsSection) ? (wanted as SettingsSection) : "accounts";
}

/** The shortest time "Trying …" is shown. */
const TRYING_MS = 600;

class AppStore {
  screen = $state<Screen>("play");
  platform = $state<Platform>("chesscom");
  /** The game open in the review (Review area); `null` shows the game list. */
  reviewId = $state<number | null>(devReviewId());

  /** Opens the start screen (once, after the settings are loaded). */
  begin(start: StartScreen) {
    const at = startAt(start, readLast());
    this.screen = at.screen;
    this.platform = at.platform;
  }

  /** Remembers the screen and platform for "Start screen: Last used". */
  remember() {
    try {
      localStorage.setItem(LAST_KEY, JSON.stringify({ screen: this.screen, platform: this.platform }));
    } catch {
      // Storage unavailable: the next start uses the default.
    }
  }

  go(screen: Screen) {
    this.screen = screen;
  }

  settingsSection = $state<SettingsSection>(readSection());

  /** Shows a Settings category (and remembers it); with `open`, goes to Settings too. */
  showSettings(section: SettingsSection, open = true) {
    this.settingsSection = section;
    try {
      localStorage.setItem(SECTION_KEY, section);
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
    if (open) this.screen = "settings";
  }

  /** A move to open the review at (half-moves from the game's start), once. */
  reviewPly = $state<number | null>(null);

  openReview(id: number, ply: number | null = null) {
    this.reviewId = id;
    this.reviewPly = ply;
    this.screen = "review";
  }

  closeReview() {
    this.reviewId = null;
  }

  playOn(platform: Platform) {
    this.platform = platform;
    this.screen = "play";
  }

  /** Play: how each platform's page stands. `unreachable` shows our own page in its place (no
   *  network, or the site does not answer); `trying` while it is loaded again. */
  pages = $state<Record<Platform, "shown" | "unreachable" | "trying">>({ chesscom: "shown", lichess: "shown" });
  private triedAt = 0;
  private tried?: () => Promise<unknown>;

  /** The backend: the page arrived, or could not be reached (again). */
  pageReachable({ platform, reachable }: ReachableEvent) {
    if (reachable) this.pages[platform] = "shown";
    else if (this.pages[platform] !== "trying") this.pages[platform] = "unreachable";
    else {
      // Without a network the answer comes at once: "Trying …" stays long enough to be seen.
      const left = Math.max(0, TRYING_MS - (Date.now() - this.triedAt));
      setTimeout(() => {
        if (this.pages[platform] === "trying") this.pages[platform] = "unreachable";
      }, left);
    }
  }

  /** Loads the page again (`load`: the reload or the start page); the same one only once at a time,
   *  since a site that does not answer can take the system a while. */
  tryAgain(load: () => Promise<unknown>) {
    const at = this.pages[this.platform];
    if (at === "trying" && load === this.tried) return;
    if (at !== "shown") {
      this.pages[this.platform] = "trying";
      this.triedAt = Date.now();
      this.tried = load;
    }
    void load();
  }

  /** Play only: the sidebar left out, so the page gets the window's width (Ctrl+Shift+F). Not
   *  remembered: every start and every return to Play shows it again. */
  sidebarHidden = $state(false);
  /** Play only: the window in full screen (F11), the sidebar hidden with it. */
  fullscreen = $state(false);
  /** The sidebar as it was before full screen, restored when it ends. */
  private hiddenBefore = false;

  /** Whether the sidebar is left out now. */
  get bare(): boolean {
    return this.screen === "play" && (this.sidebarHidden || this.fullscreen);
  }

  toggleSidebar() {
    if (this.screen !== "play" || this.fullscreen) return;
    this.sidebarHidden = !this.sidebarHidden;
  }

  setFullscreen(on: boolean) {
    if (on && this.screen !== "play") return;
    if (on === this.fullscreen) return;
    if (on) this.hiddenBefore = this.sidebarHidden;
    else this.sidebarHidden = this.hiddenBefore;
    this.fullscreen = on;
    void ipc.playFullscreen(on);
  }

  /** The window left full screen without us (the window manager): follow it. */
  fullscreenEnded() {
    if (!this.fullscreen) return;
    this.fullscreen = false;
    this.sidebarHidden = this.hiddenBefore;
  }

  /** Leaving Play: full screen off, the sidebar back. */
  leftPlay() {
    if (this.fullscreen) {
      this.fullscreen = false;
      void ipc.playFullscreen(false);
    }
    this.sidebarHidden = false;
    this.hiddenBefore = false;
  }
}

export const app = new AppStore();
