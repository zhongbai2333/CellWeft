#!/bin/sh
# Pack a binary that calls cellweft::run. Use the matching Cargo.lock
# when the application lives in a different workspace.
set -eu
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
    echo 'Usage: bundle-web.sh APP.wasm OUTPUT_DIR [Cargo.lock]' >&2
    exit 1
fi
lock=${3:-"$root/Cargo.lock"}
version=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' "$lock")
if [ -z "$version" ] || ! command -v wasm-bindgen >/dev/null || [ "$(wasm-bindgen --version)" != "wasm-bindgen $version" ]; then
    echo "Install matching CLI: cargo install wasm-bindgen-cli --locked --version $version" >&2
    exit 1
fi
mkdir -p "$2"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$2" --out-name cellweft "$1"
cp "$root"/web/*.js "$root"/web/*.css "$2/"
if [ "${CELLWEFT_WEB_NAVIGATION:-}" = history ]; then
    sed 's|<body>|<body data-navigation="history">|' "$root/web/index.html" > "$2/index.html"
else
    cp "$root/web/index.html" "$2/"
fi
