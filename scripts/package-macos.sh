#!/bin/sh
# Local preview only. Use your own signing identity and bundle id for distribution.
set -eu
if [ "$(uname -s)" != Darwin ]; then echo 'Requires macOS and Xcode.' >&2; exit 2; fi
universal=false
if [ "${1:-}" = --universal ]; then universal=true; shift; fi
if [ "$#" -gt 1 ]; then echo "Usage: scripts/package-macos.sh [--universal] [OUTPUT_DIR]" >&2; exit 2; fi
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
output=${1:-"$root/dist"}
mkdir -p "$output"
output=$(CDPATH='' cd -- "$output" && pwd)
if [ -e "$output/CellWeft.app" ] || [ -L "$output/CellWeft.app" ]; then
    echo "CellWeft.app already exists in $output" >&2
    exit 1
fi
case "${CARGO_TARGET_DIR:-}" in
    "") CARGO_TARGET_DIR=$root/native/target ;;
    /*) ;;
    *) CARGO_TARGET_DIR=$PWD/$CARGO_TARGET_DIR ;;
esac
export CARGO_TARGET_DIR
cd "$root"
work=$(mktemp -d "$output/.macos.XXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/CellWeft.app"
bin="$app/Contents/MacOS/CellWeft"
resources="$app/Contents/Resources"
icons="$work/CellWeft.iconset"
mkdir -p "$app/Contents/MacOS" "$resources" "$icons"
build() {
    cargo build --locked --release --manifest-path native/Cargo.toml -p cellweft-egui --example studio "$@"
}
if "$universal"; then
    build --target aarch64-apple-darwin
    build --target x86_64-apple-darwin
    xcrun lipo -create "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/examples/studio" \
        "$CARGO_TARGET_DIR/x86_64-apple-darwin/release/examples/studio" -output "$bin"
else
    build
    cp "$CARGO_TARGET_DIR/release/examples/studio" "$bin"
fi
icon=native/ios/Demo/Assets.xcassets/AppIcon.appiconset/CellWeft.png
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" "$icon" --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z "$((2*n))" "$((2*n))" "$icon" --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil --convert icns -o "$resources/CellWeft.icns" "$icons"
version=$(awk -F '"' '/^version = /{print $2; exit}' native/Cargo.toml)
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleIdentifier</key><string>dev.cellweft.desktop</string>
    <key>CFBundleName</key><string>CellWeft</string>
    <key>CFBundleDisplayName</key><string>CellWeft</string>
    <key>CFBundleExecutable</key><string>CellWeft</string>
    <key>CFBundleIconFile</key><string>CellWeft.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>CFBundleDevelopmentRegion</key><string>zh-Hans</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --timestamp=none --sign - "$app"
codesign --verify --strict --deep "$app"
"$bin" --help
mv "$app" "$output/"
echo "$output/CellWeft.app"
