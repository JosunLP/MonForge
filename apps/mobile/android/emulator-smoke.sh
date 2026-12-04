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

# On failure, put the relevant part of logcat into the job log: artifacts
# are not always reachable.
report() {
    adb logcat -d > "$OUT/logcat.txt" || true
    echo "---- logcat (filtered) ----"
    grep -iE "monforge|bevy|wgpu|vulkan|egl|panick|rust|AndroidRuntime|DEBUG  |libc|NativeActivity" \
        "$OUT/logcat.txt" | tail -n 150 || true
    for f in "$OUT"/*.png; do
        [ -f "$f" ] && echo "$f: $(wc -c < "$f") bytes"
    done
}
trap report EXIT

# Android drops touches while its splash screen or task snapshot still
# covers the app ("untrusted touch due to occlusion"); with software
# rendering the first frame can take long. Wait until both are gone.
wait_drawn() {
    for _ in $(seq 1 60); do
        adb shell dumpsys window > "$OUT/windows.txt" || true
        if ! grep -qE "Splash Screen $PKG|SnapshotStartingWindow" "$OUT/windows.txt"; then
            return 0
        fi
        sleep 2
    done
    echo "the starting window is still shown" >&2
    return 1
}

adb wait-for-device
adb install -r "$APK"
# Start the app and wait until the renderer is up and the first frame
# replaced the starting window (software Vulkan can take a while on a
# busy runner, and now and then the first frame never arrives). A start
# that gets stuck is retried from scratch.
launch() {
    for attempt in 1 2 3; do
        adb logcat -c || true
        adb shell am start -W -n "$PKG/android.app.NativeActivity" || true
        started=no
        for _ in $(seq 1 40); do
            if adb logcat -d | grep -qiE "wgpu|bevy_render|AdapterInfo"; then
                started=yes
                break
            fi
            sleep 3
        done
        if [ "$started" = yes ]; then
            sleep 20
            wait_drawn && return 0
        fi
        echo "attempt $attempt: the app did not come up, restarting it" >&2
        adb shell am force-stop "$PKG"
        sleep 5
    done
    echo "the app never drew its first frame" >&2
    return 1
}

launch
adb shell pidof "$PKG" || { echo "the app is not running" >&2; exit 1; }
adb exec-out screencap -p > "$OUT/1-title.png"

# Tap "Neues Abenteuer": first menu button, left column, top of three
# rows. The UI scales with min(height/640, width/1000); touch buttons are
# 64 px high with 10 px gaps above 16 px padding.
size=$(adb shell wm size | awk -F': ' '/Physical/ {print $2}' | tr -d '\r')
a=${size%x*}; b=${size#*x}
W=$(( a > b ? a : b )); H=$(( a > b ? b : a ))
read -r x y < <(awk -v W="$W" -v H="$H" 'BEGIN {
    s = H / 640; if (W / 1000 < s) s = W / 1000; if (s < 0.6) s = 0.6; if (s > 2.5) s = 2.5;
    col = (W / s - 32 - 10) / 2;
    printf "%d %d\n", (16 + col / 2) * s, H - (16 + 3 * 64 + 2 * 10 - 32) * s }')
# Lifecycle: background (saves on WillSuspend), then resume. On a busy
# runner the first tap can land before the menu is ready; then the app is
# brought back and the tap repeated.
saved=no
for attempt in 1 2 3; do
    adb shell input tap "$x" "$y"
    sleep 15
    adb exec-out screencap -p > "$OUT/2-adventure-$attempt.png"
    adb shell input keyevent KEYCODE_HOME
    for _ in $(seq 1 15); do
        sleep 2
        adb shell run-as "$PKG" find files -type f > "$OUT/files.txt" || true
        if grep -q 'slot1.sav' "$OUT/files.txt"; then
            saved=yes
            break
        fi
    done
    [ "$saved" = yes ] && break
    echo "attempt $attempt: no save written, tapping again" >&2
    adb shell am start -n "$PKG/android.app.NativeActivity"
    sleep 10
    # A frozen app is started afresh; it then shows the title again.
    if ! wait_drawn; then
        adb shell am force-stop "$PKG"
        launch
    fi
done
cat "$OUT/files.txt"
[ "$saved" = yes ] || { echo "no save was written" >&2; exit 1; }
adb shell am start -n "$PKG/android.app.NativeActivity"
sleep 10
adb exec-out screencap -p > "$OUT/3-resumed.png"
adb shell pidof "$PKG"

adb logcat -d > "$OUT/logcat.txt"
trap - EXIT
if grep -E "panicked at|FATAL EXCEPTION|Fatal signal" "$OUT/logcat.txt"; then
    echo "the app crashed" >&2
    exit 1
fi
echo "android smoke test passed"
