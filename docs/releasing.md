# Releases

**Status:** releases are made by hand: 0.1.0 was published on 2026-12-11. Continuous integration
and signed Windows builds (below, from "Checks on every pull request") are planned and not set up
yet.

## Release files

Every release carries these files, with these names:

| File | What |
| --- | --- |
| `luft-<version>-x86_64.flatpak` | Flatpak bundle; the GNOME runtime comes from Flathub (`--runtime-repo`). |
| `Luft_<version>_x64-setup.exe` | Windows installer, as Tauri names it. |
| `Luft-setup-x64.exe` | **The same installer under a fixed name**, for the README's direct link `https://github.com/MrGilfy/luft/releases/latest/download/Luft-setup-x64.exe`. Attach it to every release, or the link breaks with the next one. |
| `SHA256SUMS` | The SHA-256 of every file above (`sha256sum -c SHA256SUMS`). |

## Making a release by hand

1. **Version:** `Cargo.toml` (workspace), `app/package.json`, `app/src-tauri/tauri.conf.json`,
   a `<release>` in `packaging/linux/io.github.mrgilfy.luft.metainfo.xml`, and a section in
   `CHANGELOG.md`, all with the release date.
2. **Commit and tag:** the release commit on `main`, an annotated tag `v<version>` on it.
3. **Build from the tagged source** (a clean checkout of the tag), with `. packaging/release-env.sh`:
   - Windows: as in [`building.md`](building.md) (`packaging/windows/fetch-stockfish.sh`, then
     `npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc`).
   - Flatpak bundle:

     ```sh
     flatpak-builder --force-clean --state-dir=STATE --repo=REPO BUILD packaging/flatpak/io.github.mrgilfy.luft.yml
     flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
       REPO luft-VERSION-x86_64.flatpak io.github.mrgilfy.luft
     ```

   Then `publish/check.sh --binaries` on the installer, the bundle and the binaries inside them.
4. **Files:** copy the installer to `Luft-setup-x64.exe`, write `SHA256SUMS` over all four.
5. **Draft:** `gh release create v<version> --draft --verify-tag --title "Luft <version>"
   --notes-file NOTES` with the four files; the notes are the version's section of
   `CHANGELOG.md`. Install the bundle once (`flatpak install --user`) and look at the draft,
   then publish it.
6. **AUR** (`packaging/aur/`): after the release is public, download GitHub's archive of the tag
   (`https://github.com/MrGilfy/luft/archive/refs/tags/v<version>.tar.gz`), put its sha256 into
   `sha256sums`, run `makepkg --printsrcinfo > .SRCINFO`, build once with `makepkg`, and push
   both files to `ssh://aur@aur.archlinux.org/luft.git`; then the same two files into
   `packaging/aur/` here. The checksum must come from GitHub's archive: GitHub packs it itself,
   so a local `git archive` gives a different file.

### 0.1.0 (2026-12-11)

Tag `v0.1.0`. Files: the Flatpak bundle, the unsigned installer built from Linux (cargo-xwin and
NSIS), `Luft-setup-x64.exe` (added to the release afterwards, with `SHA256SUMS` renewed), and
`SHA256SUMS`. AUR `luft 0.1.0-1` with the archive's sha256 `9b1dfa09…5340` (in
`packaging/aur/`). Flathub: not submitted yet.

### 0.2.0 (prepared 2026-12-18)

Built on a second machine (owner, 2026-12-18), with the tools set up there apart from the
system's Rust:

- A Rust toolchain of its own (1.100.1, with the target `x86_64-pc-windows-msvc`) and
  `cargo-xwin` 0.25.0 under `~/.local/share/luft-release/` (rustup with `--no-modify-path`, so
  the system's `rust` package stays in use everywhere else).
- NSIS 3.13 built **once, from one source** (`nsis-3.13-src.tar.bz2`, the AUR's sha256 and its
  patch `a96303e`): `makensis` with the x86 stubs, plugins, UIs and Modern UI from the same scons
  run, the AUR's settings, into its own prefix, so no stubs are laid over another build:

  ```sh
  scons VERSION=3.13 PREFIX=$PREFIX PREFIX_CONF=$PREFIX/etc \
    "SKIPUTILS=Library/RegTool,MakeLangId,Makensisw,NSIS Menu,SubStart,VPatch/Source/GenPat,zip2exe" \
    SKIPDOC=all STRIP_CP=false TARGET_ARCH=x86 NSIS_MAX_STRLEN=8192 NSIS_CONFIG_LOG=yes install
  ```

  `SKIPMISC` must stay empty and `UIs` must be built: Tauri's script needs `Modern UI 2`, the
  language files and `Contrib/UIs/modern.exe` (with `SKIPMISC=all SKIPUTILS=all`, as when only the
  stubs were built for 0.1.0, makensis stops at `MUI2.nsh`). Needs `scons` and `mingw-w64-gcc`.
- `flatpak-builder` and, for the user, `org.gnome.Sdk//51` with the `rust-stable` and `node24`
  extensions (26.08).
- One local file to source before a release build (not in the repository; it sets
  `RUSTUP_HOME`, `CARGO_HOME`, `PATH` and `XWIN_ACCEPT_LICENSE`, then sources
  `packaging/release-env.sh`).

Checked with Wine (offline, separate prefix, a WebView2 entry in its registry so the
bootstrapper is skipped): the silent install writes every file, `stockfish.exe` identical, and
the silent uninstall removes `%LOCALAPPDATA%\Luft`. A friend tests the installer on Windows before
the release (not a VM); the rule 2 self-test was not repeated: the play views' code and the
WebView crates (wry 0.39.1, webview2-com 0.58.2) are as in 0.1.0.

## The opening explorer's data (release `explorer-data`)

The explorer's tree is not part of a Luft release: it hangs on a release of its own in the public
repository, tag **`explorer-data`**, so the data can be improved without a new version of Luft
(owner, 2026-12-18). Two files, always these names (the app asks for them at
`https://github.com/MrGilfy/luft/releases/download/explorer-data/`):

| File | What |
| --- | --- |
| `opening-explorer.json` | The manifest: `format`, `month`, `file`, `size`, `sha256`, `games`, `positions`. |
| `opening-explorer.bin.zst` | The tree (`luft_core::explorer`, zstd), about 20 MB for a month (an estimate until the first real build; see docs/opening-explorer-plan.md). |

The app fetches the manifest only on "Download" and "Check for new data" (Settings → Openings),
never on its own; it downloads the tree only when you click, checks its size and SHA-256 against
the manifest, reads it once and only then replaces the old file. A tree whose format is newer than
the app's (`FORMAT` in `crates/core/src/explorer.rs`) is turned down: the manifest says so before
the download ("needs a newer version of Luft"), and a file already on disk is kept but not used.

**Build it** (31 GB streamed: about 6 hours on a fast line; where Lichess sends only about 1 MB/s, 9 to 11 hours; the first full month, November 2026, was built that way on 2026-12-18/19 as a `systemd-run --user` service with a sleep inhibitor):

1. Take the newest complete month from `https://database.lichess.org/` (standard, rated; the
   month's file appears in the first days of the next month).
2. Stream it through the tool, nothing lands on disk but the result (about 31 GB downloaded; the
   counting runs at about 55,000 games a second on one core, so about half an hour for a month;
   memory up to about 10 GB):

   ```sh
   cargo build --release -p explorer-build
   curl -sL https://database.lichess.org/standard/lichess_db_standard_rated_YYYY-MM.pgn.zst \
     | zstd -dc | target/release/explorer-build --month YYYY-MM --out dist/explorer
   ```

   Defaults: a position from 100 games in a slice (`--min-games`), a move from 5 games and 1 % of
   its position, the first 15 moves, lossy counting in buckets of 5 million games (a move's count
   is at most one game per bucket short, so at most about 12 for a month). With the file already
   downloaded: `--input lichess_db_standard_rated_YYYY-MM.pgn.zst`.
3. Look at the result: the tool prints positions and size; `dist/explorer/opening-explorer.json`
   holds month, size and checksum. Try it in the app before publishing, with a throwaway profile
   and a local server:

   ```sh
   python3 -m http.server 8766 -d dist/explorer &
   XDG_CONFIG_HOME=/tmp/luft-x/config XDG_DATA_HOME=/tmp/luft-x/data \
     LUFT_EXPLORER_URL=http://127.0.0.1:8766/ npm --prefix app run tauri dev
   ```

   Settings → Openings → Download, then an opening's lesson: the numbers, the band, all ratings
   where a band has few games.

**Publish it the first time** (with `publish/check.sh` run on the export as usual; the files are
numbers and the month only):

```sh
gh release create explorer-data --repo MrGilfy/luft --target main --prerelease --latest=false \
  --title "Opening explorer data" --notes-file NOTES \
  dist/explorer/opening-explorer.bin.zst dist/explorer/opening-explorer.json
```

**It must stay a prerelease and never "latest":** the README's direct download link
(`releases/latest/download/…`) and the Windows update check (`releases/latest`, which skips
prereleases) look at the latest release, and this one is not a version of Luft. NOTES: the month,
"move counts from the Lichess open database (CC0), built with `tools/explorer-build`", and how
many games.

**Exchange the data later** (a newer month, other thresholds): build as above, then replace the
tree first and the manifest second, so the manifest never names a file that is not there yet:

```sh
gh release upload explorer-data --repo MrGilfy/luft --clobber dist/explorer/opening-explorer.bin.zst
gh release upload explorer-data --repo MrGilfy/luft --clobber dist/explorer/opening-explorer.json
gh release edit explorer-data --repo MrGilfy/luft --notes-file NOTES
```

An app that downloads in the minute between the two uploads gets a checksum error and tries
again later; nothing breaks. Installed apps see the new data when you click "Check for new data"
(the manifest's SHA-256 differs from the one they keep beside their file).

**A new format** (a change to the file's layout, `FORMAT` raised): publish it only after a Luft
release that reads it. Older apps then say "needs a newer version of Luft" and keep using the data
they have. If they should keep getting new months too, publish the new format under new names
(`opening-explorer-v2.*`) with a matching change in `app/src-tauri/src/explorer.rs`, and keep
building the old one.

**A test file** from the first part of a month's file (any cut-off download; no publishing),
with low thresholds so a small sample gives a tree:

```sh
cargo run --release -p explorer-build -- --input sample.pgn.zst \
  --month 2026-11 --min-games 5 --min-move-games 2 --allow-cut \
  --note "Test file: the first 4.4 % of the month" --out test-explorer
```

Serve `test-explorer` as above (`LUFT_EXPLORER_URL`) to try it in the app.

# Planned: continuous integration and signed builds

## Checks on every pull request

A workflow on GitHub Actions, on Ubuntu (with the WebKitGTK 4.1, GTK 3 and libsoup 3 development
packages) and on Windows:

- `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked`
- `npm ci`, `npm test` and `npm run check` in `app/`

It runs with read-only permissions and no secrets, so a pull request from a fork cannot reach
anything.

## Windows release

Started by pushing a tag `v*` (or by hand), on `windows-latest`. The build is native, not
cross-compiled, so Tauri's own NSIS is used.

1. **Build:** check out the tag; Rust and Node.js at fixed versions; `npm ci`; the lock files
   with `--locked`; the official Stockfish build fetched and checked against its sha256
   (`packaging/windows/fetch-stockfish.sh`); `. packaging/release-env.sh` (no build-machine
   paths in the binary); `npx tauri build --no-bundle`; `publish/check.sh --binaries` on the
   result.
2. **Sign the program:** `luft.exe` is submitted to [SignPath](https://signpath.io/) with its
   GitHub Action (`signpath/github-action-submit-signing-request`), which waits for the signed
   file.
3. **Installer:** the NSIS installer is bundled with the signed `luft.exe` (`tauri bundle`), then
   signed the same way.
4. **Release draft:** the signed installer (also as `Luft-setup-x64.exe`), the Flatpak bundle
   and `SHA256SUMS` go into a release draft. It is published by hand after a look at it.

Safeguards:

- Every action is pinned to a commit SHA; workflow permissions are minimal (`contents: write`
  only for the release job).
- The SignPath API token lives only in a protected `release` environment that needs a manual
  approval for every run.
- SignPath verifies that the artifact was built by GitHub Actions from this repository's tag
  (origin verification), so nothing built elsewhere can be signed.

## Signing through the SignPath Foundation

The SignPath Foundation signs open-source projects free of charge. It asks for:

- an OSI-approved license (GPL-3.0-or-later) and a public repository with the build in GitHub
  Actions;
- a code signing policy page in the repository, naming who may approve a signing request;
- multi-factor authentication for everyone with write access.

Limits:

- Only files built from this repository are signed. `stockfish.exe` is the official,
  unchanged Stockfish build and stays as its project ships it.
- Windows SmartScreen may still warn about a new program until the certificate and the release
  have built up reputation.

## Linux

Once Luft is on Flathub, Flathub builds the Flatpak from the tagged source
(`packaging/flatpak/`); the AUR package builds the tagged source as well. Until then the bundle
is built as in "Making a release by hand".
