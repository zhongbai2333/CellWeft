#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# The CLI and the crate use a versioned binding format.
version=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' Cargo.lock)
if ! command -v wasm-bindgen >/dev/null || [ "$(wasm-bindgen --version)" != "wasm-bindgen $version" ]; then
  echo "Install matching CLI: cargo install wasm-bindgen-cli --locked --version $version" >&2
  exit 1
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked --target wasm32-unknown-unknown -p cellweft-settings
mkdir -p target/site
wasm-bindgen --target web --out-dir target/site --out-name settings \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/cellweft-settings.wasm"
cp examples/settings/index.html target/site/
echo "Preview: python3 -m http.server 8080 --bind 127.0.0.1 --directory target/site"
