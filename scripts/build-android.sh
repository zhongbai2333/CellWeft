#!/bin/sh
# Cross-compile the native runtime, then package the reusable AAR and the demo.
set -eu
. "$(dirname "$0")/mobile-env.sh"
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}
if [ -z "$ndk" ]; then
    echo 'Set ANDROID_NDK_HOME to the installed Android NDK.' >&2
    exit 1
fi
out="$cw_native/android/Generated"
mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXX")
trap 'rm -rf "$work"' EXIT
for abi in ${CW_ANDROID_ABIS:-arm64-v8a x86_64}; do
    case "$abi" in
        arm64-v8a) target=aarch64-linux-android; linker=CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER ;;
        x86_64) target=x86_64-linux-android; linker=CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER ;;
        *) echo "Unsupported ABI $abi" >&2; exit 1 ;;
    esac
    clang=
    for candidate in "$ndk"/toolchains/llvm/prebuilt/*/bin/"${target}26-clang"; do
        if [ -x "$candidate" ]; then clang=$candidate; break; fi
    done
    if [ -z "$clang" ]; then echo "Cannot locate the NDK compiler for $target" >&2; exit 1; fi
    export "$linker=$clang"
    cw_build_mobile --target "$target" --crate-type cdylib \
        -- -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-soname,libcellweft_mobile.so
    mkdir -p "$work/jniLibs/$abi"
    cp "$CARGO_TARGET_DIR/$target/release/libcellweft_mobile.so" "$work/jniLibs/$abi/"
done
if [ -e "$out/jniLibs" ]; then mv "$out/jniLibs" "$work/previous"; fi
mv "$work/jniLibs" "$out/"
if [ "${1:-}" = "--libs-only" ]; then exit 0; fi
cd "$cw_native/android"
"${GRADLE_BIN:-./gradlew}" --no-daemon :cellweft:assembleRelease :app:assembleDebug "$@"
