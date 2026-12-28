#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  ""|--web|--browser) ;;
  *) echo "Usage: scripts/check.sh [--web|--browser] [chromium webkit firefox]" >&2; exit 2 ;;
esac
cargo fmt --all -- --check
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo clippy --locked -p cellweft --no-default-features --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo build --locked -p cellweft-settings -p cellweft-profile -p cellweft-studio
cargo build --locked -p cellweft-gallery
scripts/check-features.sh
python3 scripts/test-native.py
python3 scripts/dependencies.py --check

if [ "${1:-}" = --web ] || [ "${1:-}" = --browser ]; then
  target=wasm32-unknown-unknown
  cargo clippy --locked --workspace --target "$target" -- -D warnings
  tree=$(cargo tree --workspace --locked --target "$target" --edges normal --prefix none)
  if printf '%s\n' "$tree" | grep -Eq '^(crossterm|tempfile|arboard) '; then
    echo "Native dependency found in browser build" >&2
    exit 1
  fi
fi
if [ "${1:-}" = --browser ]; then
  shift
  scripts/build-web.sh
  node scripts/test-web.cjs "$@"
fi
