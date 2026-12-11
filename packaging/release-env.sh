# Sourced before every release build (Linux, Windows, the rule 2 self-test, the Arch package):
#
#   . packaging/release-env.sh
#
# Rust writes source paths into binaries (panic locations, debug info): those of the build
# machine name its user and folders. This remaps them: the repository to "luft", Cargo's home
# to "cargo", rustup's to "rustup", anything else under the home folder to "~". publish/check.sh
# --binaries checks the result. The flags go through CARGO_ENCODED_RUSTFLAGS, so paths with
# spaces work; flags already in RUSTFLAGS are kept. cargo-xwin passes them on to its own.

_luft_root=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." && pwd)
_luft_flags=()
# rustc applies the last matching prefix: the general one first, the repository last.
_luft_map() { # path name
  [ -n "$1" ] || return 0
  _luft_flags+=("--remap-path-prefix=$1=$2")
  # Native Windows builds (Git Bash): rustc sees the Windows form of the path.
  if command -v cygpath > /dev/null 2>&1; then _luft_flags+=("--remap-path-prefix=$(cygpath -w "$1")=$2"); fi
}
_luft_map "$HOME" "~"
_luft_map "${CARGO_HOME:-$HOME/.cargo}" cargo
_luft_map "${RUSTUP_HOME:-$HOME/.rustup}" rustup
_luft_map "$_luft_root" luft
if [ -n "${RUSTFLAGS:-}" ]; then read -r -a _luft_old <<< "$RUSTFLAGS"; _luft_flags=("${_luft_old[@]}" "${_luft_flags[@]}"); fi
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; printf '%s' "${_luft_flags[*]}")
export CARGO_ENCODED_RUSTFLAGS
unset RUSTFLAGS _luft_root _luft_flags _luft_old
unset -f _luft_map
