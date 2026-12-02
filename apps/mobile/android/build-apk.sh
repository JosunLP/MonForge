#!/usr/bin/env bash
# Packages the native libraries built by cargo-ndk into a signed APK.
#
#   cargo ndk -t arm64-v8a -t x86_64 --platform 26 \
#     -o apps/mobile/android/jniLibs build -p monforge-mobile --release
#   apps/mobile/android/build-apk.sh
#
# Needs ANDROID_HOME (SDK with build-tools and a platform) and a JDK for
# keytool. DEBUGGABLE=1 marks the APK debuggable (needed for `run-as` in
# the emulator smoke test). Without KEYSTORE a debug keystore is created, which is fine for
# sideloading but not for store releases.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HERE="$ROOT/apps/mobile/android"
SDK="${ANDROID_HOME:?ANDROID_HOME must point to the Android SDK}"
BUILD_TOOLS="$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)"
PLATFORM="$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)"
OUT="$ROOT/target/android-apk"

if ! ls "$HERE"/jniLibs/*/libmonforge_mobile.so >/dev/null 2>&1; then
    echo "no native libraries in $HERE/jniLibs; run cargo ndk first" >&2
    exit 1
fi

rm -rf "$OUT"
mkdir -p "$OUT/stage/lib"
cp -r "$HERE"/jniLibs/* "$OUT/stage/lib/"

echo "build-tools: $BUILD_TOOLS"
echo "platform:    $PLATFORM"
DEBUG_FLAG=()
if [ "${DEBUGGABLE:-0}" = 1 ]; then
    DEBUG_FLAG=(--debug-mode)
fi
"$BUILD_TOOLS/aapt2" link "${DEBUG_FLAG[@]}" \
    --manifest "$HERE/AndroidManifest.xml" \
    -I "$PLATFORM/android.jar" \
    -o "$OUT/unaligned.apk"
(cd "$OUT/stage" && zip -qr "$OUT/unaligned.apk" lib)
"$BUILD_TOOLS/zipalign" -f -p 4 "$OUT/unaligned.apk" "$OUT/aligned.apk"

KEYSTORE="${KEYSTORE:-$OUT/debug.keystore}"
if [ ! -f "$KEYSTORE" ]; then
    keytool -genkeypair -keystore "$KEYSTORE" -storepass android -keypass android \
        -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=Android Debug,O=Android,C=US" >/dev/null
fi
"$BUILD_TOOLS/apksigner" sign \
    --ks "$KEYSTORE" --ks-pass "pass:${KEYSTORE_PASS:-android}" \
    --out "$OUT/monforge.apk" "$OUT/aligned.apk"
"$BUILD_TOOLS/apksigner" verify --print-certs "$OUT/monforge.apk" | head -3
ls -l "$OUT/monforge.apk"
