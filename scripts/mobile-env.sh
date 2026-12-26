# Sourced by build-ios.sh and build-android.sh. Keep host binaries, documents
# and generated bindings for each workspace in that workspace.
if [ -n "${CW_APP_ROOT:-}" ]; then
    CW_APP_ROOT=$(CDPATH='' cd -- "$CW_APP_ROOT" && pwd)
    if [ ! -f "$CW_APP_ROOT/Cargo.toml" ] || [ ! -d "$CW_APP_ROOT/native" ]; then
        echo "CW_APP_ROOT must point to a CellWeft consumer project." >&2
        exit 2
    fi
    cw_native="$CW_APP_ROOT/native"
    cw_default_target="$CW_APP_ROOT/target"
else
    cw_native=$(CDPATH='' cd -- "$(dirname "$0")/../native" && pwd)
    cw_default_target="$cw_native/target"
fi
case "${CARGO_TARGET_DIR:-}" in
    "") CARGO_TARGET_DIR=$cw_default_target ;;
    /*) ;;
    *) CARGO_TARGET_DIR=$PWD/$CARGO_TARGET_DIR ;;
esac
export CARGO_TARGET_DIR
cd "$(dirname "$0")/.."

cw_build_mobile() {
    if [ -n "${CW_APP_ROOT:-}" ]; then
        cargo rustc --locked --manifest-path "$CW_APP_ROOT/Cargo.toml" --lib --release \
            --no-default-features --features mobile "$@"
    else
        cargo rustc --locked --manifest-path native/Cargo.toml -p cellweft-mobile \
            --lib --release "$@"
    fi
}
