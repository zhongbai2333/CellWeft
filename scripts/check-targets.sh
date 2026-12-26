#!/bin/sh
# Preinstall the matching rust-std for each target you intend to check.
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
  set -- x86_64-pc-windows-msvc x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu \
    x86_64-unknown-linux-musl wasm32-unknown-unknown \
    aarch64-apple-ios aarch64-apple-ios-sim aarch64-linux-android
fi
for platform in "$@"; do
  echo "Checking $platform"
  case "$platform" in
    *-ios|*-ios-sim|*-android*|*-androideabi)
      cargo check --locked -p cellweft-core --target "$platform" ;;
    wasm32-unknown-unknown)
      cargo check --locked --workspace --target "$platform" ;;
    *)
      cargo check --locked --workspace --all-targets --target "$platform" ;;
  esac
done
