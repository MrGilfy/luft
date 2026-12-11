#!/usr/bin/env bash
# Builds the Arch package in a neutral folder, so that no path of yours ends up in it: makepkg
# writes its build folder into the package's .BUILDINFO, and Rust paths are remapped
# (packaging/release-env.sh). The package lands next to this script.
#
#   packaging/arch/build.sh [makepkg options, e.g. -si]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=${LUFT_PKG_DIR:-/var/tmp/luft-pkg}
mkdir -p "$work"
cp "$here/PKGBUILD" "$work/"
cd "$work"
LUFT_ROOT=$(cd "$here/../.." && pwd) makepkg -f "$@"
cp -f "$work"/luft-*.pkg.tar.zst "$here/"
