<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
    <img alt="Luft: play chess and review your games" src="docs/images/banner-light.svg" width="640">
  </picture>
</p>

<p align="center">
  Luft is a free chess app for your computer: play online, then see what happened in your games.
</p>

<p align="center">
  <img alt="Reviewing a game in Luft: the board, the move in question and a short explanation" src="docs/images/review.png" width="100%">
</p>

## Install

**Windows:** download
**[Luft-setup-x64.exe](https://github.com/MrGilfy/luft/releases/latest/download/Luft-setup-x64.exe)**
and run it. Windows may warn that it protected your PC, because the installer is not signed yet:
choose **More info**, then **Run anyway**.

**Linux:** download `luft-0.2.0-x86_64.flatpak` from the
[latest release](https://github.com/MrGilfy/luft/releases/latest), then:

```sh
flatpak install --user ./luft-0.2.0-x86_64.flatpak
```

**Arch Linux:** `yay -S luft`, or any other AUR helper.

## Play

Play on chess.com or Lichess right inside Luft, logged in as usual. When a game is over, Luft
brings it in and reviews it by itself.

While you play, Luft does no analysis at all: it only ever looks at finished games.

<p align="center"><img alt="Playing on Lichess inside Luft" src="docs/images/play.png" width="100%"></p>

## Review

Every game gets a short summary: how well each side played, and the moments that decided it.
A coach says in plain words what went wrong and what was better.

<p align="center"><img alt="The summary of a game: accuracy and the key moments" src="docs/images/review-summary.png" width="100%"></p>

## Puzzles

Your own mistakes come back as puzzles, until you find the better move.

<p align="center"><img alt="A puzzle made from a mistake in one of the games" src="docs/images/puzzles.png" width="100%"></p>

## Openings

Learn an opening move by move, with one sentence on why each move is played. The explorer shows
how often each move is played by players at your level.

<p align="center"><img alt="An opening lesson with the explorer below it" src="docs/images/openings.png" width="100%"></p>

## Insights

See how you play over time: your results, your openings and the mistakes that cost you most.

<p align="center"><img alt="Insights: results, accuracy and openings across many games" src="docs/images/insights.png" width="100%"></p>

---

**Your data stays with you.** No account, no tracking. What Luft connects to, and when:
[PRIVACY.md](PRIVACY.md). Fair play in detail: [docs/fair-play.md](docs/fair-play.md).

**Build it yourself:** [docs/building.md](docs/building.md).

**License:** GPL-3.0-or-later ([LICENSE](LICENSE)). Luft uses Stockfish, data and code from
Lichess, and more: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Luft is not affiliated with
chess.com or Lichess.

<sub>AI assistance was used in developing Luft.</sub>
