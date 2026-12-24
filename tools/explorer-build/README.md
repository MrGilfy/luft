# explorer-build

Builds the data behind Luft's opening explorer: how often each move was played from a position,
and how those games ended, counted from a month of rated standard games of the
[Lichess open database](https://database.lichess.org/) (CC0). Luft does not ship this data; it
downloads it on request from the release
[`explorer-data`](https://github.com/MrGilfy/luft/releases/tag/explorer-data) of this
repository, a prerelease of its own, so the data can be renewed without a new version of Luft.

## What it writes

Two files into `--out`, always with these names:

| File | What |
| --- | --- |
| `opening-explorer.bin.zst` | The tree of positions and moves (`luft_core::explorer`, zstd). |
| `opening-explorer.json` | The manifest: format, month, file, size, SHA-256, games, positions, and an optional note. |

The app reads the manifest first and downloads the tree only when asked; it checks the tree's
size and SHA-256 against the manifest before it uses it, and turns down a format newer than its
own (`FORMAT` in `crates/core/src/explorer.rs`).

## Build it

Take a complete month from <https://database.lichess.org/> (standard, rated) and stream it
through the tool, so only the result lands on disk:

```sh
cargo build --release -p explorer-build
curl -sL https://database.lichess.org/standard/lichess_db_standard_rated_YYYY-MM.pgn.zst \
  | zstd -dc | target/release/explorer-build --month YYYY-MM --out dist/explorer
```

With the month's file already downloaded: `--input lichess_db_standard_rated_YYYY-MM.pgn.zst`
instead of the pipe. The tool prints the number of games and positions and the file's size.

Defaults, each with its option:

- a position is kept from 100 games in a slice, a speed (blitz or rapid) with a rating band
  (`--min-games`);
- a move is kept from 5 games (`--min-move-games`) and 1 % of its position's games
  (`--min-move-permille 10`);
- the first 15 moves of each game are counted;
- counting is lossy in buckets of 5 million games (`--bucket-games`): a move's count is at most
  one game per bucket short.

`--max-games N` stops after N games, `--note TEXT` puts a note into the manifest (the app shows
it beside the month, for example for a sample), and `--allow-cut` keeps the games of a file that
ends early instead of failing.

A month's file is large (about 31 GB compressed for a recent month), and counting all of it takes
a lot of memory: a whole month does not fit in 31 GB yet, so the data published at the moment is
a sample of one month, as its note says.

## Try it in the app

Serve the result locally and point a throwaway profile at it:

```sh
python3 -m http.server 8766 --bind 127.0.0.1 -d dist/explorer &
XDG_CONFIG_HOME=/tmp/luft-x/config XDG_DATA_HOME=/tmp/luft-x/data \
  LUFT_EXPLORER_URL=http://127.0.0.1:8766/ npm --prefix app run tauri dev
```

Then Settings, Openings, Download, and an opening's lesson.

A small test file from the first part of a month (any download cut off early) needs low
thresholds to give a tree:

```sh
cargo run --release -p explorer-build -- --input sample.pgn.zst \
  --month YYYY-MM --min-games 5 --min-move-games 2 --allow-cut \
  --note "test file: a part of the month" --out test-explorer
```

The example `mock` (`examples/mock.rs`) writes the explorer data of the interface's browser
preview (`app/src/lib/mockExplorer.ts`) from such a tree, for the lines given to it.
