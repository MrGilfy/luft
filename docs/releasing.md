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
