#!/bin/sh
# Host checks need Rust only. Device checks run only on an explicit target.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  "")
    manifest=native/Cargo.toml
    cargo fmt --manifest-path "$manifest" --all -- --check
    cargo test --manifest-path "$manifest" --locked --workspace --all-features
    cargo clippy --manifest-path "$manifest" --locked --workspace --all-features --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$manifest" --locked --workspace --no-deps
    python3 scripts/dependencies.py --native --check
    python3 scripts/test-scaffold.py
    ;;
  android)
    shift
    scripts/build-android.sh :app:lintDebug :cellweft:lintDebug :app:assembleDebugAndroidTest \
      :app:assembleRelease :app:assemblePreview "$@"
    python3 scripts/verify-apk.py native/android/app/build/outputs/apk/preview/app-preview.apk
    ;;
  ios)
    scripts/build-ios.sh
    project=native/ios/CellWeftDemo.xcodeproj
    if [ -n "${2:-}" ]; then
      xcodebuild test -project "$project" -scheme CellWeftDemo -configuration Debug \
        -destination "platform=iOS Simulator,id=$2" -derivedDataPath "$PWD/target/ios" \
        -parallel-testing-enabled NO
    else
      for platform in "iOS Simulator" "iOS"; do
        xcodebuild build -project "$project" -scheme CellWeftDemo -configuration Release \
          -destination "generic/platform=$platform" -derivedDataPath "$PWD/target/ios" \
          CODE_SIGNING_ALLOWED=NO
      done
    fi
    ;;
  *)
    echo 'Usage: scripts/check-native.sh [android [--offline] | ios [SIMULATOR_UDID]]' >&2
    exit 2
    ;;
esac
