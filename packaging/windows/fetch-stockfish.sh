#!/bin/sh
# Fetches the official Stockfish 19 build for Windows (x86-64 universal: it picks the best
# variant for the CPU when it starts) for the installer, checks it against its sha256 and puts
# stockfish.exe with its license files into packaging/windows/stockfish/ (not committed).
# One download from Stockfish's GitHub release page.
set -eu
cd "$(dirname "$0")"

URL=https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-windows-x86-64-universal.zip
SHA256=3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7

if [ -f stockfish/stockfish.exe ] && [ -f stockfish/.sha256 ] && [ "$(cat stockfish/.sha256)" = "$SHA256" ]; then
  echo "stockfish/stockfish.exe is there"
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -A "luft-build" -o "$tmp/sf.zip" "$URL"
echo "$SHA256  $tmp/sf.zip" | sha256sum -c -
unzip -q "$tmp/sf.zip" -d "$tmp"

rm -rf stockfish
mkdir stockfish
cp "$tmp/stockfish/stockfish-windows-x86-64-universal.exe" stockfish/stockfish.exe
cp "$tmp/stockfish/Copying.txt" "$tmp/stockfish/AUTHORS" stockfish/
echo "$SHA256" > stockfish/.sha256
echo "stockfish/stockfish.exe ready"
