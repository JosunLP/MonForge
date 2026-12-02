#!/usr/bin/env bash
# Xcode build phase: builds libmonforge_mobile.a for the SDK being built.
# Runs cargo with a clean environment, because Xcode's SDKROOT and
# compiler settings would break the host build scripts.
set -euo pipefail

case "${PLATFORM_NAME:-iphonesimulator}" in
    iphonesimulator) target=aarch64-apple-ios-sim ;;
    *) target=aarch64-apple-ios ;;
esac
root="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$root"
path="${CARGO_HOME:-$HOME/.cargo}/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
# Resolve cargo first: BSD env looks the program up in the old PATH.
# `CARGO` (e.g. an xcodebuild setting) wins; otherwise common locations.
cargo=""
if [ -n "${CARGO:-}" ] && [ -x "$CARGO" ]; then
    cargo="$CARGO"
fi
for dir in "${CARGO_HOME:-}/bin" "$HOME/.cargo/bin" /opt/homebrew/bin /usr/local/bin; do
    if [ -z "$cargo" ] && [ -x "$dir/cargo" ]; then
        cargo="$dir/cargo"
        break
    fi
done
if [ -z "$cargo" ]; then
    echo "error: cargo not found (HOME=$HOME, CARGO_HOME=${CARGO_HOME:-unset})" >&2
    ls -la "$HOME/.cargo/bin" >&2 || true
    exit 1
fi
path="$(dirname "$cargo"):$path"
echo "Building monforge-mobile for $target with $cargo"
exec env -i HOME="$HOME" PATH="$path" TERM="${TERM:-dumb}" \
    ${CARGO_HOME:+CARGO_HOME="$CARGO_HOME"} ${RUSTUP_HOME:+RUSTUP_HOME="$RUSTUP_HOME"} \
    "$cargo" build -p monforge-mobile --release --target "$target"
