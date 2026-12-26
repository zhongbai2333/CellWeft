#!/bin/sh
# Build the Swift package's binary dependency. No signing or device required.
set -eu
. "$(dirname "$0")/mobile-env.sh"
export IPHONEOS_DEPLOYMENT_TARGET=16.0
kit="$cw_native/ios"
if [ -n "${CW_APP_ROOT:-}" ]; then kit="$kit/GeneratedKit"; fi
out="$kit/Generated"
mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXX")
trap 'rm -rf "$work"' EXIT
build() {
    cw_build_mobile --target "$1" --crate-type staticlib
    mkdir -p "$work/$1"
    cp "$CARGO_TARGET_DIR/$1/release/libcellweft_mobile.a" "$work/$1/libCellWeftBridge.a"
}
device=aarch64-apple-ios
build "$device"
# Xcode builds both simulator architectures for a generic destination. Keep
# device ARM64 separate from simulator ARM64, even on Apple Silicon.
build aarch64-apple-ios-sim
build x86_64-apple-ios
mkdir "$work/simulator"
xcrun lipo -create \
    "$work/aarch64-apple-ios-sim/libCellWeftBridge.a" \
    "$work/x86_64-apple-ios/libCellWeftBridge.a" \
    -output "$work/simulator/libCellWeftBridge.a"
headers="$PWD/native/bridge/include"
xcodebuild -create-xcframework \
    -library "$work/$device/libCellWeftBridge.a" -headers "$headers" \
    -library "$work/simulator/libCellWeftBridge.a" -headers "$headers" \
    -output "$work/CellWeftBridge.xcframework"
if [ -e "$out/CellWeftBridge.xcframework" ]; then
    mv "$out/CellWeftBridge.xcframework" "$work/previous.xcframework"
fi
mv "$work/CellWeftBridge.xcframework" "$out/"
if [ -n "${CW_APP_ROOT:-}" ]; then
    cp native/ios/Package.swift "$kit/"
    cp -R native/ios/Sources "$work/"
    if [ -e "$kit/Sources" ]; then mv "$kit/Sources" "$work/previousSources"; fi
    mv "$work/Sources" "$kit/"
fi
echo "$out/CellWeftBridge.xcframework"
