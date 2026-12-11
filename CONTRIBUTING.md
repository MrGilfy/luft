# Contributing

Bug reports and ideas are welcome as issues; the templates ask for what helps. For larger changes,
please open an issue first and say what you have in mind, so we can agree on the direction before
you spend time on it.

## What Luft is, and is not

Luft is for studying finished games. Some things it will not do, whatever the request:

- **No help during a game.** Analysis, explanations and puzzles only use finished games, and the
  play view is never shown next to the analysis board or the training tools.
- **No access to the play pages.** The chess.com and Lichess views are plain browser views: no
  injected scripts, no reading of the page, no listening to its traffic.
- **Documented interfaces only.** The chess.com Published-Data API and the Lichess API, used as
  documented: no scraping, no reverse engineering.
- **No playing platform.** No bots, no games against the computer.
- **Nothing leaves the computer** unless the user asks for it: no accounts, no telemetry.

Why, and how it is built: [`docs/fair-play.md`](docs/fair-play.md).

## Making a change

How to build, test and package: [`docs/building.md`](docs/building.md). How the code is
organised: [`docs/architecture.md`](docs/architecture.md).

Before you open a pull request:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cd app && npm test && npm run check
```

A few conventions:

- Code, comments, commit messages and documentation are in English.
- Text in the interface lives in the message catalog (`app/src/lib/i18n/en.ts`), never in a
  component.
- The interface follows the design system in [`design/system/`](design/system/design-system.md):
  its tokens instead of fixed colours, and its components before new ones.
- Keep to the style of the surrounding code; please do not reformat whole files.
- New dependencies need a license that fits GPL-3.0-or-later, and an entry in
  `THIRD-PARTY-NOTICES.md`. Stockfish is never compiled in; Luft talks to it as a separate
  program.
- Tests for anything that decides something: the review, motifs, puzzles, imports.
- Small commits that each do one thing.

## License

Luft is licensed under GPL-3.0-or-later. By contributing, you agree that your contribution is
licensed the same way.
