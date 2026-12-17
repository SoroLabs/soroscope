#!/usr/bin/env bash
set -euo pipefail

# Unified contract test/build runner (issue #1606).
#
# Every crate under contracts/ is a member of the root Cargo workspace, so
# each `cargo -p <package>` call shares one target directory and one
# Cargo.lock. The script discovers contracts from contracts/*/Cargo.toml and
# runs them one by one so CI logs show which contract failed.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONTRACTS_DIR="$REPO_ROOT/contracts"
CARGO="${CARGO:-cargo}"
WASM_TARGET="${WASM_TARGET:-wasm32-unknown-unknown}"

usage() {
  cat <<'USAGE'
Build and test every Soroban contract crate in the workspace.

Usage:
  scripts/test-contracts.sh [options] [contract ...]

Options:
  --wasm           Also build the wasm32-unknown-unknown release for every
                   contract that declares a cdylib target.
  --no-test        Skip `cargo test` (useful with --wasm for build-only checks).
  --list           Print the contract inventory and exit.
  -h, --help       Show this help.

Arguments:
  contract ...     Contract directory names (e.g. liquidity_pool). Defaults to
                   every crate under contracts/.

Environment:
  CARGO            Cargo binary. Defaults to cargo.
  WASM_TARGET      WASM build target. Defaults to wasm32-unknown-unknown
                   (install it with `rustup target add wasm32-unknown-unknown`).

Examples:
  scripts/test-contracts.sh
  scripts/test-contracts.sh --wasm
  scripts/test-contracts.sh --wasm liquidity_pool
USAGE
}

die() {
  echo "error: $*" >&2
  exit 1
}

DO_TEST=1
DO_WASM=0
LIST_ONLY=0
SELECTED=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --wasm) DO_WASM=1; shift ;;
    --no-test) DO_TEST=0; shift ;;
    --list) LIST_ONLY=1; shift ;;
    -h|--help) usage; exit 0 ;;
    -*) die "unknown option: $1" ;;
    *) SELECTED+=("$1"); shift ;;
  esac
done

# Package name from the [package] section (first `name = "..."` in Cargo.toml).
package_name() {
  awk -F'"' '/^name[[:space:]]*=/{print $2; exit}' "$1/Cargo.toml"
}

supports_wasm() {
  grep -q 'cdylib' "$1/Cargo.toml"
}

CONTRACT_DIRS=()
if [[ ${#SELECTED[@]} -gt 0 ]]; then
  for name in "${SELECTED[@]}"; do
    dir="$CONTRACTS_DIR/$name"
    [[ -f "$dir/Cargo.toml" ]] || die "unknown contract '$name' (expected $dir/Cargo.toml)"
    CONTRACT_DIRS+=("$dir")
  done
else
  for dir in "$CONTRACTS_DIR"/*/; do
    [[ -f "$dir/Cargo.toml" ]] || continue
    CONTRACT_DIRS+=("${dir%/}")
  done
fi

[[ ${#CONTRACT_DIRS[@]} -gt 0 ]] || die "no contract crates found under $CONTRACTS_DIR"

if [[ "$LIST_ONLY" == "1" ]]; then
  printf '%-28s %-42s %s\n' "CONTRACT" "PACKAGE" "WASM"
  for dir in "${CONTRACT_DIRS[@]}"; do
    wasm="no"
    if supports_wasm "$dir"; then
      wasm="yes"
    fi
    printf '%-28s %-42s %s\n' "$(basename "$dir")" "$(package_name "$dir")" "$wasm"
  done
  exit 0
fi

[[ "$DO_TEST" == "1" || "$DO_WASM" == "1" ]] || die "nothing to do: both tests and WASM builds are disabled"
command -v "$CARGO" >/dev/null 2>&1 || die "cargo not found (set CARGO or install the Rust toolchain)"

tested=0
built=0
wasm_skipped=0

for dir in "${CONTRACT_DIRS[@]}"; do
  name="$(basename "$dir")"
  pkg="$(package_name "$dir")"
  echo "==> $name ($pkg)"

  if [[ "$DO_TEST" == "1" ]]; then
    "$CARGO" test --locked --manifest-path "$REPO_ROOT/Cargo.toml" -p "$pkg"
    tested=$((tested + 1))
  fi

  if [[ "$DO_WASM" == "1" ]]; then
    if supports_wasm "$dir"; then
      "$CARGO" build --locked --manifest-path "$REPO_ROOT/Cargo.toml" \
        -p "$pkg" --target "$WASM_TARGET" --release
      built=$((built + 1))
    else
      echo "    skipping WASM build: $name is a library-only crate (no cdylib target)"
      wasm_skipped=$((wasm_skipped + 1))
    fi
  fi
done

echo "Done. Contracts tested: $tested, WASM builds: $built, WASM skipped (library-only): $wasm_skipped"
