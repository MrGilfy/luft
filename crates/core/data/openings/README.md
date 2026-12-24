# Opening names

`a.tsv` … `e.tsv` from [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings), commit `48a8c0e733facfdc9a3723fe882e51ec28014074` (2026-11-20), unchanged. License: CC0-1.0 (public domain dedication).

Columns: `eco`, `name`, `pgn` (the moves leading to the named position). `crates/core/src/opening.rs` replays every line and indexes the final position, so games are matched by position.

## Luft's own files

- `library.json`: the Library's openings with their main lines and our own short texts. Names and moves of the variations come from the data above.
- `answers.tsv`: the answer practiced where a line ends with the other side's move, chosen with Stockfish 19.
- `lesson-deviations.tsv`: what opponents often play instead of a lesson's move, with answers checked with Stockfish 19. How often: counted in the [Lichess open database](https://database.lichess.org/) (CC0-1.0), November 2026.
- `lesson-fixed.tsv`: lesson moves whose sentence is written by hand.

All texts are written for Luft, nothing is copied. License: GPL-3.0-or-later, as the rest of Luft.
