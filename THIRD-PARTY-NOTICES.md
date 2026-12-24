# Third-party notices

Luft is licensed under the GNU General Public License v3.0 or later (see `LICENSE`). It uses the following third-party components. All of them are under licenses compatible with GPL-3.0-or-later.

This file is the overview. The full license texts of every bundled Rust crate (366 for Linux) and npm package (28) are in `THIRD-PARTY-LICENSES.txt`, generated from the lock files by `packaging/notices/generate.py`, which also stops on any license not compatible with GPL-3.0-or-later. Both files are installed with the app (Flatpak: `/app/share/licenses/io.github.mrgilfy.luft/`, Arch package: `/usr/share/licenses/luft/`).

## Bundled with the app

### Interface (npm, `app/package.json`)

| Component | Version | License | Use |
|---|---|---|---|
| Svelte | 5.59.2 | MIT | UI framework |
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT | IPC to the Rust side |
| @tauri-apps/plugin-dialog | 2.9.0 | MIT OR Apache-2.0 | file chooser (engine, PGN files) |
| @tauri-apps/plugin-clipboard-manager | 2.5.0 | MIT OR Apache-2.0 | clipboard ("Copy PGN") |
| Lucide (`@lucide/svelte`) | 1.83.0 | ISC; icons derived from Feather are MIT | icons |
| Figtree (`@fontsource/figtree`) | 5.3.0 | SIL Open Font License 1.1 | UI typeface |
| Fraunces (`@fontsource-variable/fraunces`) | 5.3.0 | SIL Open Font License 1.1 | the word "Luft" beside the mark |

Lucide: ISC License, Copyright (c) 2026 Lucide Icons and Contributors. The icons Lucide derived from the Feather project are under the MIT License, Copyright (c) 2013-present Cole Bemis (list in Lucide's `LICENSE`).

The fonts are bundled locally; the app makes no requests to font services.

### Desktop shell and core (Rust, `Cargo.lock`)

| Component | Version | License | Use |
|---|---|---|---|
| Tauri | 2.13.0 | Apache-2.0 OR MIT | window, UI WebView, IPC |
| tauri-plugin-opener | 2.7.3 | Apache-2.0 OR MIT | open links in the system browser |
| tauri-plugin-dialog (with rfd 0.18) | 2.9.0 | Apache-2.0 OR MIT (rfd: MIT) | file chooser |
| tauri-plugin-clipboard-manager (with arboard 3.7) | 2.5.0 | Apache-2.0 OR MIT (arboard: MIT OR Apache-2.0) | clipboard |
| wry | 0.58.2 | Apache-2.0 OR MIT | play WebViews |
| gtk-rs (`gtk`), `webkit2gtk` bindings | 0.19 / 3.0 | MIT | Linux window and WebKitGTK access |
| ureq | 3.5.2 | MIT OR Apache-2.0 | HTTP for the platform APIs |
| shakmaty | 0.30.3 | GPL-3.0-or-later | chess rules: move checking, SAN/UCI, FEN, Zobrist hashes |
| pgn-reader | 0.29.2 | GPL-3.0-or-later | PGN parsing |
| rusqlite (with `libsqlite3-sys`) | 0.43.0 / 0.40.0 | MIT | SQLite access |
| SQLite (compiled in via `libsqlite3-sys`, feature `bundled`) | 3.x | public domain | game database |
| chessground (`@lichess-org/chessground`, npm) | 10.5.0 | GPL-3.0-or-later | board |
| chessops (npm) | 0.15.1 | GPL-3.0-or-later | chess rules in the interface |
| cburnett piece set (in chessground's assets) | – | GPL-2.0-or-later (Colin M.L. Burnett) | pieces |
| rustls / rustls-platform-verifier | 0.23 / 0.7 | Apache-2.0 OR ISC OR MIT / MIT OR Apache-2.0 | TLS, system trust store |
| ring | 0.17 | Apache-2.0 AND ISC | cryptography for rustls |
| serde, serde_json, toml | 1 / 1 / 1 | MIT OR Apache-2.0 | settings and API data |
| directories | 6 | MIT OR Apache-2.0 | XDG / AppData paths |
| thiserror | 2 | MIT OR Apache-2.0 | error types |

Transitive Rust dependencies (about 330 crates for Linux) are under MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, BSL-1.0 (Windows clipboard: clipboard-win, error-code), Unicode-3.0, Unlicense, 0BSD, CC0 or MPL-2.0 (cssparser, selectors, dtoa-short, option-ext; MPL-2.0 is compatible with GPL-3.0 through its secondary-license clause). No crate is under a license incompatible with GPL-3.0-or-later. TLS certificates are checked against the system's trust store; no CA bundle is shipped.

### Sounds (`app/src/assets/sounds/`)

From two packs by Kenney (www.kenney.nl), both under CC0 1.0 (public domain dedication, https://creativecommons.org/publicdomain/zero/1.0/). No attribution is required; we credit Kenney anyway. Re-encoded as Ogg Vorbis, some quieter so all sounds are about equally loud.

| File | Source | Pack |
|---|---|---|
| `move.ogg` | `impactWood_light_003.ogg` | Impact Sounds 1.0 |
| `capture.ogg` | `impactWood_heavy_004.ogg` | Impact Sounds 1.0 |
| `castle.ogg` | `impactWood_light_001.ogg`, then `impactWood_light_003.ogg` 110 ms later | Impact Sounds 1.0 |
| `check.ogg` | `glass_002.ogg` (−4 dB) | Interface Sounds |
| `promote.ogg` | `maximize_008.ogg` (−7 dB) | Interface Sounds |
| `end.ogg` | `bong_001.ogg` (+1 dB, peaks limited) | Interface Sounds |
| `correct.ogg` | `confirmation_001.ogg` (−8 dB) | Interface Sounds |
| `wrong.ogg` | `error_008.ogg` | Interface Sounds |

### The coaches' portraits (`app/public/coaches/burl.svg`, `app/public/coaches/mila.svg`)

Burl's and Mila's portraits are put together from Open Peeps by Pablo Stanley (https://www.openpeeps.com/), under CC0 1.0 (public domain dedication, https://creativecommons.org/publicdomain/zero/1.0/), through DiceBear's "Open Peeps" style (https://www.dicebear.com/styles/open-peeps, itself CC0 1.0 for the design). Only parts (Burl: the "grayShort" head, the "full2" beard, the "serious" face, the "glasses2" glasses; Mila: the "bun" head and the "smile" face) and colors were chosen (`design/coach/gen-avatars.mjs`); each SVG keeps its source and license in its metadata. DiceBear's code (MIT) ran once to make the file and is not part of the app. No attribution is required; we credit Pablo Stanley anyway.

### Drawn for Luft

The app icon (`design/icon/`) and the small pawn that marks a side (`design/system/fonts/luft-pawn.woff`) are our own drawings, under Luft's license.

## Not bundled, used at runtime

| Component | License | How |
|---|---|---|
| WebKitGTK (Linux) | LGPL-2.1 / BSD | system library, dynamically linked |
| WebView2 (Windows) | Microsoft software license | part of Windows |
| Stockfish | GPL-3.0-or-later | separate program, talked to via UCI; never compiled in. On Linux installed by the user; the Flatpak and the Windows installer ship it (below). Any UCI engine can be chosen in Settings. |

## Shipped as a separate program in the Flatpak

| Component | Version | License | How |
|---|---|---|---|
| Stockfish | 19 | GPL-3.0-or-later | built from the release source (https://github.com/official-stockfish/Stockfish, tag `sf_19`) as its own program `/app/bin/stockfish`, with its default network `nn-1a298aa575a0.nnue` from the Stockfish project; talked to via UCI, not linked. Its `Copying.txt` and `AUTHORS` are installed next to Luft's licenses. |

## Shipped as a separate program in the Windows installer

| Component | Version | License | How it is used |
|---|---|---|---|
| Stockfish | 19 | GPL-3.0-or-later | the official, unchanged build `stockfish-windows-x86-64-universal.zip` from the release (https://github.com/official-stockfish/Stockfish/releases/tag/sf_19, sha256 checked by `packaging/windows/fetch-stockfish.sh`), installed as its own program `stockfish.exe` next to `luft.exe`; talked to via UCI, not linked. Its `Copying.txt`, `AUTHORS` and a note naming the exact source (tag `sf_19` and its source archive, attached to each release) are installed in `stockfish\`. |

## Data and services

- Platform data comes from the chess.com Published-Data API and the Lichess API, used as documented, with the app's User-Agent and one request at a time. chess.com and Lichess are names of their respective owners; this app is not affiliated with either.
- The expected-points model's coefficients were fitted on the Lichess open database (CC0); no database content is shipped.
- Opening names from [`lichess-org/chess-openings`](https://github.com/lichess-org/chess-openings), CC0-1.0, bundled in `crates/core/data/openings/` (commit and details in its README). The texts of the Library and the lessons there and in the app are our own, written for Luft; how often opponents leave a lesson's line was counted in the Lichess open database (CC0).
- Lichess puzzle database (CC0), downloaded on request into the data folder, not shipped.
- The opening explorer's data: move counts built with `tools/explorer-build` from a month of the Lichess open database (CC0), published as its own release asset (tag `explorer-data`), downloaded on request into the data folder, not shipped.
- Syzygy endgame tables from the Lichess mirror (free to use), downloaded on request, not shipped.
- Test fixtures (`crates/adapters/tests/fixtures/`) are answers of the public APIs with the opponents' names replaced.
