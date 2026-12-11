# Opening names

`a.tsv` … `e.tsv` from [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings), commit `48a8c0e733facfdc9a3723fe882e51ec28014074` (2026-11-20), unchanged. License: CC0-1.0 (public domain dedication).

Columns: `eco`, `name`, `pgn` (the moves leading to the named position). `crates/core/src/opening.rs` replays every line and indexes the final position, so games are matched by position.
