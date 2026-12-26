#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
if [ "${1:-}" = "--web" ]; then
    cargo check --locked --workspace --target wasm32-unknown-unknown
fi
