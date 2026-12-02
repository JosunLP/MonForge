#!/usr/bin/env bash
# Smoke test on a running emulator/device (adb on PATH): install, start,
# start a new adventure by touch, background the app, check that the
# save was written, bring it back and check the process survived.
# Screenshots and logcat land in $OUT (default: android-smoke/).
set -euxo pipefail

APK="${1:-target/android-apk/monforge.apk}"
PKG=org.monforge.starteradventure
OUT="${OUT:-android-smoke}"
mkdir -p "$OUT"

adb wait-for-device
adb install -r "$APK"
adb logcat -c
adb shell am start -W -n "$PKG/android.app.NativeActivity"
sleep 40
adb exec-out screencap -p > "$OUT/1-title.png"

# Tap "Neues Abenteuer": first menu button, left column, top row. The UI
# scales with min(height/640, width/1000); touch buttons are 64 px high.
size=$(adb shell wm size | awk -F': ' '/Physical/ {print $2}' | tr -d '\r')
a=${size%x*}; b=${size#*x}
W=$(( a > b ? a : b )); H=$(( a > b ? b : a ))
read -r x y < <(awk -v W="$W" -v H="$H" 'BEGIN {
    s = H / 640; if (W / 1000 < s) s = W / 1000; if (s < 0.6) s = 0.6; if (s > 2.5) s = 2.5;
    col = (W / s - 32 - 10) / 2;
    printf "%d %d\n", (16 + col / 2) * s, H - (16 + 64 + 10 + 32) * s }')
adb shell input tap "$x" "$y"
sleep 15
adb exec-out screencap -p > "$OUT/2-adventure.png"

# Lifecycle: background (saves on WillSuspend), then resume.
adb shell input keyevent KEYCODE_HOME
sleep 8
adb shell run-as "$PKG" find files -type f | tee "$OUT/files.txt"
grep -q 'slot1.sav' "$OUT/files.txt"
adb shell am start -n "$PKG/android.app.NativeActivity"
sleep 10
adb exec-out screencap -p > "$OUT/3-resumed.png"
adb shell pidof "$PKG"

adb logcat -d > "$OUT/logcat.txt"
if grep -E "panicked at|FATAL EXCEPTION|Fatal signal" "$OUT/logcat.txt"; then
    echo "the app crashed" >&2
    exit 1
fi
echo "android smoke test passed"
