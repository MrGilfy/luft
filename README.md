<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
    <img alt="Luft: chess analysis and training, on your own computer" src="docs/images/banner-light.svg" width="640">
  </picture>
</p>

<p align="center">
  <img alt="License: GPL-3.0-or-later" src="docs/images/badge-license.svg">&nbsp;
  <img alt="Platforms: Linux and Windows" src="docs/images/badge-platforms.svg">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/review-dark.png">
    <img alt="Reviewing a game: the board with the move in question, the engine's evaluation and a short explanation" src="docs/images/review-light.png" width="100%">
  </picture>
</p>

Luft is a desktop app for studying your own chess. It brings in your finished games from
chess.com, Lichess or PGN files, analyses them with Stockfish on your computer, explains the
moments that decided them in plain words, and turns your mistakes into puzzles. chess.com and
Lichess can also be opened inside the app to play as usual; Luft never looks at a game in
progress.

Everything stays on your computer: no account, no telemetry, no server of ours. Which
connections Luft makes, and when, is listed in [`PRIVACY.md`](PRIVACY.md). Luft runs on Linux
and Windows and is free software.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/review-summary-dark.png"><img alt="The summary of a reviewed game: accuracy per phase and every move class for both players" src="docs/images/review-summary-light.png" width="49%"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/insights-dark.png"><img alt="Insights: accuracy, results and the most common mistakes across all games" src="docs/images/insights-light.png" width="49%"></picture>
</p>
<p align="center"><sub>The summary of a game, and Insights across all of them.</sub></p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/puzzles-dark.png"><img alt="A puzzle made from a mistake in one of your own games" src="docs/images/puzzles-light.png" width="49%"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/endgames-dark.png"><img alt="An endgame drill: mate with king and queen against the king" src="docs/images/endgames-light.png" width="49%"></picture>
</p>
<p align="center"><sub>Puzzles from your own mistakes, and endgames against perfect play.</sub></p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/openings-dark.png"><img alt="The opening library: common openings as small boards" src="docs/images/openings-light.png" width="49%"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/opening-line-dark.png"><img alt="One opening with its idea and its main line" src="docs/images/opening-line-light.png" width="49%"></picture>
</p>
<p align="center"><sub>The opening library, and one line to learn.</sub></p>

## What it does

**Review.** Every finished game gets an accuracy, a class for each move and its key moments.
Luft says in plain words what a move won or lost and what was better, and shows the engine's
lines, an evaluation graph and an analysis board. You can play a moment again and see how your
new move would have done.

**Puzzles** come from your own mistakes and, if you download it, from the Lichess puzzle
database. Your own come back after a few days until they stick; timed runs are there for speed.

**Openings.** A library of common openings, each with its idea in a few sentences and its main
line. Lines you want to know go on a list, and Luft drills them by playing the other side.

**Endgames.** Basic mates and the key pawn, rook and queen endings, played against perfect
defence from endgame tables.

**Insights** show how you play over time: results, openings, accuracy by phase, time use and the
motifs that cost you most. Every number opens the games behind it.

**Play.** chess.com and Lichess open in their own pages inside Luft, logged in as usual, and new
games come in once they are finished.

The whole app works from the keyboard, in light and dark.

## Installation

**Windows** (64-bit, tested on Windows 11): download the installer,
**[Luft-setup-x64.exe](https://github.com/MrGilfy/luft/releases/latest/download/Luft-setup-x64.exe)**,
and run it. It installs for your user, without administrator rights, and brings the official
Stockfish build along. The installer is not signed yet, so Windows SmartScreen shows "Windows
protected your PC" on the first start: check the file against `SHA256SUMS` on the
[release page](https://github.com/MrGilfy/luft/releases/latest), then choose **More info → Run
anyway**. Signing is planned, see the [code signing policy](docs/code-signing.md). On the first
start Luft asks whether it may check for updates once a day; it asks nothing before you answer.

**Linux, Flatpak** (any distribution): download `luft-0.1.0-x86_64.flatpak` from the
[release page](https://github.com/MrGilfy/luft/releases/latest) and install it with

```sh
flatpak install --user ./luft-0.1.0-x86_64.flatpak
```

It brings its own Stockfish; the GNOME runtime it needs comes from Flathub, which the command
offers to set up. A later version is installed the same way. Luft will come to Flathub itself,
with updates through your software center.

**Arch Linux, AUR:**

```sh
yay -S luft
```

or with any other AUR helper. It builds Luft from this repository's source against the system's
WebKitGTK. Stockfish is an optional dependency (`stockfish` in the AUR); any UCI engine can be
chosen in Settings instead.

**From source:** see [Building](#building).

## Fair play

Luft is for studying finished games, never for help during one.

- **Only finished games** are analysed, explained or turned into puzzles, and the play view is
  never shown next to the analysis board or the training tools.
- **Engines pause while you play.** As long as the play view is open, the background analysis
  rests and the analysis board's engine is stopped.
- **Nothing touches the play pages.** chess.com and Lichess run in plain browser views: no
  scripts, no reading of the page, no listening to its traffic, no channel back to the app.
- **Documented interfaces only:** the chess.com Published-Data API and the Lichess API, one
  request at a time.

How this is built and checked: [`docs/fair-play.md`](docs/fair-play.md). Luft is not affiliated
with chess.com or Lichess; their names belong to their owners.

## Building

Luft is a [Tauri](https://tauri.app/) app: Rust for the core and Svelte for the interface. With
Rust, Node.js and the WebKitGTK development files (Linux) installed:

```sh
cd app
npm ci
npx tauri dev       # run with live reload
npx tauri build     # release build
```

Tests, packaging and the Windows build: [`docs/building.md`](docs/building.md). How the code is
organised: [`docs/architecture.md`](docs/architecture.md). How the review rates moves:
[`docs/review.md`](docs/review.md).

## License

GPL-3.0-or-later, see [`LICENSE`](LICENSE). Third-party components and their licenses are listed
in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md), with the full texts in
[`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt).

## Thanks

- [Stockfish](https://stockfishchess.org/), the engine behind every analysis, run as a separate
  program.
- [Lichess](https://lichess.org/) for its open game database, which the review's model of
  winning chances was fitted on, its puzzle database, the opening names of
  [chess-openings](https://github.com/lichess-org/chess-openings) and its endgame tables, and for
  [chessground](https://github.com/lichess-org/chessground) and
  [chessops](https://github.com/niklasf/chessops), which draw the board and know the rules in the
  interface.
- [shakmaty](https://github.com/niklasf/shakmaty) and
  [pgn-reader](https://github.com/niklasf/pgn-reader) for chess rules and PGN in Rust.
- [Kenney](https://www.kenney.nl/) for the sounds, [Open Peeps](https://www.openpeeps.com/) by
  Pablo Stanley through [DiceBear](https://www.dicebear.com/) for the coach's portrait, and
  Colin M.L. Burnett for the pieces.
- [Tauri](https://tauri.app/), [wry](https://github.com/tauri-apps/wry),
  [Svelte](https://svelte.dev/), [Lucide](https://lucide.dev/), Figtree, Fraunces and every other
  component in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).

---

<sub>AI assistance was used in developing Luft.</sub>
