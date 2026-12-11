# Continuous integration and releases

**Status: planned.** Nothing of this is set up yet; it is set up together with the first public
release.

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
4. **Release draft:** the signed installer and a `SHA256SUMS` file go into a release draft. It is
   published by hand after a look at it.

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

The Flatpak is built by Flathub from the tagged source (`packaging/flatpak/`); the AUR package
builds the tagged source as well. Neither needs a step here beyond the tag.

Until Flathub, a release also carries a Flatpak bundle, built from the tagged source:

```sh
flatpak-builder --force-clean --state-dir=STATE --repo=REPO BUILD packaging/flatpak/io.github.mrgilfy.luft.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  REPO luft-VERSION-x86_64.flatpak io.github.mrgilfy.luft
```

**AUR** (`packaging/aur/PKGBUILD`): it builds GitHub's archive of the tag. After the tag is
public, download that archive, put its sha256 into `sha256sums`, run `makepkg --printsrcinfo >
.SRCINFO`, and push both files to `ssh://aur@aur.archlinux.org/luft.git`. GitHub makes the
archive on request; its checksum has to be taken from the public archive, not from a local
`git archive`.
