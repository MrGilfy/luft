# Fair play

Luft helps you learn from games you have finished. It must never become a help during a game.
Luft cannot prevent cheating, but it must not make it convenient. Three rules hold for every
change, and the code refers to them by number.

## Rule 1: no help during ongoing games

Analysis, explanations and puzzles only use finished games from the public archives (or PGN
files). The analysis board, the engine lines and the endgame tables live only in the training
areas, with no connection to the play view.

Since Luft cannot see whether a game is running in a play view (rule 2), it never shows a play
view next to the training tools:

- The interface has no split layout of a play page and the analysis board, the engine lines or
  the endgame tables. Play is a screen of its own.
- **Engines pause while you play.** As long as the Play view is visible, the background analysis
  pauses its engine processes (`app/src-tauri/src/analysis.rs`) and the analysis board's engine
  is stopped (`live.rs`). They continue when you leave Play.
- **Playing on from a mistake is training.** "Play on from here" in the review starts from a position
  of a finished game. While Play is open the button is gone, a running exercise ends, and the app
  starts no engine for it (`app/src-tauri/src/play_on.rs`).

## Rule 2: no access to the play pages

chess.com and Lichess run in plain browser views. Luft does not inject JavaScript, read the
page, listen to its network traffic, run initialization scripts, or open any channel between the
page and the app.

How this is enforced (`app/src-tauri/src/play/`):

- **Not created through Tauri.** Tauri puts its own objects (`__TAURI_INTERNALS__`, IPC) into
  every web view it creates, including foreign pages. The play views are therefore created
  directly with [wry](https://github.com/tauri-apps/wry), with no IPC handler, no initialization
  scripts, no `evaluate_script` and no developer tools.
- **Navigation sees only addresses.** The navigation policy (`crates/core/src/navigation.rs`)
  decides from the target URL and the kind of navigation, like an address bar: link clicks to
  other sites open in the system browser, login flows and redirects stay. Nothing from the page
  is read, and only host names are ever logged.
- **A page that cannot be reached.** The browser view reports that an address could not be loaded
  (no network, no such address, no answer), and that a page has arrived; Luft hears nothing else.
  When an address cannot be reached, the whole view is hidden and Luft's own interface says so,
  with a button that loads the same address again. Nothing is put into the view.
- **Windows:** WebView2 gives every page `window.chrome.webview.postMessage`. Nothing in Luft
  listens to it, and it is switched off for the play views before their first page loads, so a
  page cannot send anything to the app.
- **Separate profiles:** each platform's view has its own data folder, apart from Luft's own
  interface.

**Self-test.** A separate build (`--features rule2-selftest`, never shipped; see
[`building.md`](building.md)) opens the play views, through exactly the same code path, on a
local test page instead of the platforms. The page checks from the inside whether anything was
added to it (Tauri objects, extra scripts, a message channel) and shows the result. As a
cross-check, the same page in a Tauri web view must fail, which shows that the test would see an
injection. On Windows the test build also logs whether a message posted by the page arrives:
from the play views nothing may arrive, from the cross-check it must.

## Rule 3: documented interfaces only

Games come from the chess.com Published-Data API and the Lichess API, used as documented: a
User-Agent that names the app, rate limits respected, one request at a time, no scraping and no
reverse engineering.

If the user agrees (the welcome screen asks once; Settings → Data changes it later), the
Windows version asks GitHub's REST API once a day for Luft's latest release
(`/repos/MrGilfy/luft/releases/latest`), with the User-Agent `Luft/<version>` and nothing else;
a newer version shows a link to its release page, nothing is downloaded. Before the answer
nothing is asked. The Flatpak and the Linux packages never ask: their package manager brings updates.

## Also

- Luft has no accounts and no telemetry; all data stays on your computer.
- Luft uses none of chess.com's designs, piece sets, sounds, move-rating symbols or logos.
- Stockfish is never compiled in: it runs as a separate program, talked to through UCI.
