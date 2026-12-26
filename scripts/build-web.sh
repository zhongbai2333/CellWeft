#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
CARGO_PROFILE_RELEASE_STRIP=none cargo build --release --locked --target wasm32-unknown-unknown -p cellweft-settings -p cellweft-profile
export_dir="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release"
bundle_example() {
    scripts/bundle-web.sh "$export_dir/cellweft-$1.wasm" "$2"
    sed "s|<!-- examples -->|<a href=\"$3\" aria-label=\"$4\"><span aria-hidden=\"true\" class=\"destination\">$4 <span class=\"jump\">↗</span></span></a>|" \
        web/index.html > "$2/index.html"
}
bundle_example settings target/site ./profile/ 个人资料
bundle_example profile target/site/profile ../ 阅读样式
echo "Preview with python3 scripts/preview.py"
