# Packaging

Two formats for Linux:

- **Flatpak** (`flatpak/`), the main format for every distribution: GNOME 51 runtime, built
  offline, Stockfish built from source and shipped inside, narrow permissions.
- **Arch package** (`arch/PKGBUILD`) against the system's WebKitGTK; Stockfish is an optional
  dependency (from the AUR, or any UCI engine chosen in Settings).

Shared files: `linux/` (desktop file, AppStream metainfo), `icons/` (the app icon: scalable and
symbolic SVG, PNG 16, 32, 64, 128, 256, 512; made from `design/icon/` by `design/icon/export.py`,
which also writes the Tauri icons), `notices/generate.py` (full third-party license texts).

The two installs keep separate profiles: the Flatpak under `~/.var/app/io.github.mrgilfy.luft/`,
the Arch package under `~/.config/luft` and `~/.local/share/luft`.

## Flatpak

Needs `flatpak-builder` and, from Flathub: `org.gnome.Sdk//51`,
`org.freedesktop.Sdk.Extension.rust-stable//26.08`, `org.freedesktop.Sdk.Extension.node24//26.08`
and, for the lint, `org.flatpak.Builder`.

```sh
# Build and install for the current user (state and build folders outside the repository)
flatpak-builder --user --install --force-clean \
  --state-dir=/tmp/luft-fb/state --repo=/tmp/luft-fb/repo /tmp/luft-fb/build \
  packaging/flatpak/io.github.mrgilfy.luft.yml
flatpak run io.github.mrgilfy.luft

# Flathub's checks
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest packaging/flatpak/io.github.mrgilfy.luft.yml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo /tmp/luft-fb/repo
```

After a change to `Cargo.lock` or `app/package-lock.json`, regenerate the offline sources with
[flatpak-builder-tools](https://github.com/flatpak/flatpak-builder-tools):

```sh
python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json
# npm: from a copy of package.json and package-lock.json without node_modules next to them
flatpak-node-generator npm /path/to/copy/package-lock.json -o packaging/flatpak/node-sources.json
```

Local builds take the working tree (`type: dir`); for Flathub the source becomes the git
repository with a tag and its commit.

**Stockfish** is built as `x86-64-universal` (`arm64-universal` on aarch64): one binary that picks
the best build for the CPU when it starts, and takes avx2 instead of bmi2 on AMD Excavator and
Zen 1/2, where pext/pdep run in microcode (`src/universal/entry_x86.cpp` in Stockfish 19). The
default network is a source of the module, so `make` does not download anything.

## Arch package

```sh
packaging/arch/build.sh -si
```

Builds the committed state (`HEAD`) of this repository, in a neutral folder
(`/var/tmp/luft-pkg`, or `LUFT_PKG_DIR`): makepkg writes its build folder into the package's
`.BUILDINFO`, and the build remaps Rust's source paths (`packaging/release-env.sh`), so no path
of yours ends up in the package. `namcap` notes the reference to
`$startdir`: that is how a local package finds its sources; a package for the AUR would use the
git repository with a tag instead.

## AUR

`aur/PKGBUILD` is the package for the AUR: the same build as `arch/`, but from the release's
source archive on GitHub (`archive/refs/tags/v<version>.tar.gz`). After a release: the sha256 of
GitHub's archive of the tag into `sha256sums` (GitHub packs it itself, so a local `git archive`
gives a different file), `makepkg --printsrcinfo > .SRCINFO`, one build with `makepkg`, then both
files to the AUR.

## License texts

```sh
(cd app && npm ci) && python3 packaging/notices/generate.py
```

writes `THIRD-PARTY-LICENSES.txt` and stops on any license not compatible with
GPL-3.0-or-later. Both formats install it with `LICENSE` and `THIRD-PARTY-NOTICES.md`.
