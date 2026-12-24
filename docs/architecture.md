# Architecture

Luft is a [Tauri 2](https://tauri.app/) desktop app: a Rust backend and a Svelte 5 interface in
one window. The chess logic lives in plain Rust libraries that know nothing about the window, so
they can be tested on their own.

```
app/                 the desktop app
  src/               interface: Svelte 5 + TypeScript (screens, components, message catalog)
  src-tauri/         Rust shell: window, commands, background work, play views
crates/
  core/              platform-neutral logic: games, PGN, UCI engine, review, explanations,
                     puzzles, openings, endgames, insights, settings, paths
  adapters/          chess.com and Lichess: the documented public APIs
  store/             SQLite database: games, reviews, engine cache, training progress
  analysis/          engine pool and the analysis of a whole game
design/system/       design tokens and components (the interface imports them)
design/icon/         the app icon's sources and export script
packaging/           Flatpak, Arch package, Windows installer, license notices
tools/explorer-build/ builds the opening explorer's data from the Lichess open database
```

## One window, two kinds of web views

- **The interface** is a Tauri WebView with IPC to the Rust side. It only ever loads Luft's own
  local files.
- **The play views** for chess.com and Lichess are plain browser views, created directly with
  [wry](https://github.com/tauri-apps/wry) and not through Tauri, so nothing of Luft runs in
  them. Each platform has its own data folder, so logins persist and stay separate. See
  [`fair-play.md`](fair-play.md).

On Linux the views are WebKitGTK, on Windows WebView2. The platform-specific code lives in
`app/src-tauri/src/play/linux.rs` and `windows.rs`.

## Data flow

1. **Sync:** the adapters fetch finished games from the platforms' public archives (one request
   at a time, with a User-Agent naming the app), or a PGN file is imported. Games are stored
   with their metadata in the local database.
2. **Analysis:** a background manager takes one game at a time (the one open in the review
   first). A pool of low-priority engine processes searches every position with a fixed node
   budget, three lines each; positions where a special class is possible are searched again
   more deeply. Results are cached per position and engine setting, so a changed rule only
   re-classifies.
3. **Review:** `crates/core/src/review` turns the engine lines into move classes, accuracy, key
   moments and game phases ([`review.md`](review.md)). `crates/core/src/explain` derives the
   facts behind each explanation; the interface words them.
4. **Training:** puzzles are built from the analyzed games (and optionally the Lichess puzzle
   database), openings come from the bundled library and the Lichess opening data, endgame drills
   from endgame tables. Insights are computed from the stored games and reviews.

The engine is any UCI engine, Stockfish by default, always as a separate program
(`crates/core/src/uci.rs`, `engine.rs`). It is never compiled into Luft.

## Conventions

- Everything is local: data and settings in the platform's folders (XDG on Linux, AppData on
  Windows), found through the `directories` crate.
- Interface strings live in one message catalog (`app/src/lib/i18n/`); the app is English only
  for now.
- The interface uses the design system's tokens and components (`design/system/`), never raw
  colors.
- Database changes are numbered migrations (`crates/store/migrations/`).
