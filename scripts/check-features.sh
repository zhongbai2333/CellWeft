#!/bin/sh
# Exercise each optional API in isolation. cargo test --workspace unifies
# the gallery's dependency features, so it cannot replace these checks.
set -eu
cd "$(dirname "$0")/.."
# Run adapter tests without the examples' implicit dependency features.
for package in cellweft-core cellweft-ratatui cellweft-host cellweft; do
    cargo test --locked -p "$package" --no-default-features
done
# Banners and startup must work without clipboard, art or motion features.
cargo test --locked -p cellweft --no-default-features --features overlays --test layers
cargo test --locked -p cellweft --no-default-features --features motion,overlays --test fades
for features in "" components widgets art motion overlays widgets,art widgets,motion art,motion full; do
    echo "cellweft-core features = [$features]"
    cargo clippy --locked -p cellweft-core --no-default-features --features "$features" \
        --all-targets -- -D warnings
    cargo test --locked -p cellweft-core --no-default-features --features "$features" \
        --test components --test art --test motion --test cues --test button_cues --test composition --test navigation --test spatial --test background --test alignment --test overlays
done
# Optional sets enable no new runtime dependencies.
lean=$(cargo tree --locked -p cellweft-core --no-default-features --edges normal --prefix none)
full=$(cargo tree --locked -p cellweft-core --features full --edges normal --prefix none)
if [ "$lean" != "$full" ]; then
    echo "Unexpected runtime dependencies in the full feature set." >&2
    exit 1
fi
lean_host=$(cargo tree --locked -p cellweft --no-default-features --edges normal --prefix none)
layer_host=$(cargo tree --locked -p cellweft --no-default-features --features overlays --edges normal --prefix none)
if [ "$lean_host" != "$layer_host" ]; then
    echo "Unexpected host dependencies when enabling overlays." >&2
    exit 1
fi
echo "Verified 10 feature sets with identical runtime dependencies."
