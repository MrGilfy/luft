# Building and testing

## Requirements

- Rust (stable, edition 2024) and Cargo
- Node.js 24 and npm
- Linux: the WebKitGTK 4.1, GTK 3 and libsoup 3 development packages (on Arch: `webkit2gtk-4.1`,
  `gtk3`, `libsoup3`; on Fedora: `webkit2gtk4.1-devel`, `gtk3-devel`, `libsoup3-devel`)
- A UCI engine at runtime, usually Stockfish (from your distribution, or chosen in Settings)

## Run and build

```sh
cd app
npm ci
npx tauri dev       # development build with live reload
npx tauri build     # release build
```

**A development build has its own data:** settings, games and logins live in directories named
`luft-dev` (Linux: `~/.config/luft-dev` and `~/.local/share/luft-dev`; Windows: the app's folders
with `-dev` added), so it never changes those of an installed Luft. It starts empty. Any build with
debug assertions counts as one.

**The database:** before a newer Luft raises it to a new schema, it writes a copy next to it
(`luft.sqlite.backup-<time>-v<schema>`, the newest three are kept) and reads it back; without a good
copy nothing is changed. To go back to an older version, close Luft, move `luft.sqlite`,
`luft.sqlite-wal` and `luft.sqlite-shm` away and rename the copy to `luft.sqlite`.

**Release builds** (anything given to others: Linux, Windows, the self-test, packages) first
source `packaging/release-env.sh` in the shell that builds. It remaps the build machine's paths
(repository, Cargo, rustup, home folder), which Rust otherwise writes into the binary:

```sh
. packaging/release-env.sh    # from the repository root, once per shell
cd app && npx tauri build
```

The interface alone also runs in a normal browser with sample data, for design work:
`npm run dev`, then open the printed address with `?mock`.

## Tests and checks

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cd app && npm test && npm run check
```

Some tests in `crates/core` use the small CC0 samples in `crates/core/tests/data/`.

### Rule 2 self-test

A separate build checks that nothing reaches the play views (see [`fair-play.md`](fair-play.md)):

```sh
. packaging/release-env.sh
cd app && npx tauri build --no-bundle -- --features rule2-selftest
```

It opens the play views on a local test page instead of chess.com and Lichess, uses only a
temporary folder, and is never shipped.

## Packages

- **Flatpak and Arch package:** [`packaging/README.md`](../packaging/README.md). The Flatpak
  builds fully offline from `packaging/flatpak/` and builds Stockfish from its release source.
- **License texts:** `python3 packaging/notices/generate.py` (after `npm ci` in `app/`) writes
  `THIRD-PARTY-LICENSES.txt` and stops on any license not compatible with GPL-3.0-or-later.

### Windows installer

The installer is an NSIS setup for the current user, with the official Stockfish build next to
`luft.exe`. It can be built on Windows, or cross-built from Linux with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```sh
packaging/windows/fetch-stockfish.sh     # the official Stockfish build, checked by its sha256
. packaging/release-env.sh               # no local paths in the binaries
cd app
npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc
```

Cross-building needs `makensis` 3 whose x86 stubs and plugins come from the same build as the
compiler: mixing a distribution's `makensis` with stubs from another NSIS build gives an
installer that finishes without unpacking anything. On Windows, Tauri downloads a matching NSIS
itself.
