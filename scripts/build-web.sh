#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
CARGO_PROFILE_RELEASE_STRIP=none cargo build --release --locked --target wasm32-unknown-unknown -p cellweft-settings -p cellweft-profile -p cellweft-studio
# Build the gallery separately so Cargo cannot unify its optional controls
# into the three minimal, independently downloadable examples.
CARGO_PROFILE_RELEASE_STRIP=none cargo build --release --locked --target wasm32-unknown-unknown -p cellweft-gallery --bin cellweft-gallery --example monitor --example adjust --example flow --example layers
export_dir="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release"
bundle_example() {
    rm -f "$2/fields.js" "$2/dialogs.js" "$2/touch.js"
    scripts/bundle-web.sh "$export_dir/cellweft-$1.wasm" "$2"
    links=""
    if [ "$1" = gallery ]; then
        links='<!-- tasks --><a href="../monitor/"><span class="destination">值守概览</span></a><a href="../adjust/"><span class="destination">调节灯光</span></a><a href="../flow/"><span class="destination">日志导出</span></a><a href="../layers/"><span class="destination">灯塔交接</span></a><!-- /tasks -->'
    fi
    sed "s|<!-- examples -->|$links<a href=\"$3\"><span class=\"destination\">$4</span></a><a href=\"$5\"><span class=\"destination\">$6</span></a><a href=\"$7\"><span class=\"destination\">$8</span></a>|" \
        web/index.html > "$2/index.html"
}
bundle_example settings target/site ./profile/ 个人资料 ./studio/ 排版工作台 ./gallery/ 潮汐观测站
bundle_example profile target/site/profile ../ 阅读样式 ../studio/ 排版工作台 ../gallery/ 潮汐观测站
bundle_example studio target/site/studio ../ 阅读样式 ../profile/ 个人资料 ../gallery/ 潮汐观测站
bundle_example gallery target/site/gallery ../ 阅读样式 ../profile/ 个人资料 ../studio/ 排版工作台
# Separate binaries: opening a gallery or a minimal form never fetches the
# task examples. Only the multi-page flow owns browser navigation.
for demo in monitor adjust flow layers; do
    out="target/site/$demo"
    scripts/bundle-web.sh "$export_dir/examples/$demo.wasm" "$out"
    body="<body>"
    if [ "$demo" = flow ]; then body='<body data-navigation="history">'; fi
    sed -e "s|<body>|$body|" -e 's|<!-- examples -->|<a href="../monitor/"><span class="destination">值守概览</span></a><a href="../adjust/"><span class="destination">调节灯光</span></a><a href="../flow/"><span class="destination">日志导出</span></a><a href="../layers/"><span class="destination">灯塔交接</span></a><a href="../gallery/"><span class="destination">完整展示</span></a>|' web/index.html > "$out/index.html"
done
echo "Preview with python3 scripts/preview.py"
