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
exec env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin" \
    TERM="${TERM:-dumb}" ${CARGO_HOME:+CARGO_HOME="$CARGO_HOME"} ${RUSTUP_HOME:+RUSTUP_HOME="$RUSTUP_HOME"} \
    cargo build -p monforge-mobile --release --target "$target"
