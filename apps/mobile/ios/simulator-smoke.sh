#!/usr/bin/env bash
# Smoke test in the iOS simulator: install, start (MONFORGE_AUTOSTART skips
# the title screen, simctl cannot tap), render, background the app, check
# that the save was written, bring it back and check the process survived.
# Screenshots and logs land in $OUT (default: ios-smoke/).
set -euxo pipefail

APP="${1:-build/ios/Build/Products/Release-iphonesimulator/MonForge.app}"
BUNDLE=org.monforge.starteradventure
OUT="${OUT:-ios-smoke}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

udid=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
for runtime in sorted(devices, reverse=True):
    if "iOS" in runtime:
        for d in devices[runtime]:
            if d["name"].startswith("iPhone"):
                print(d["udid"]); sys.exit()
sys.exit("no iPhone simulator available")')

report() {
    xcrun simctl spawn "$udid" log show --last 15m --style compact \
        --predicate 'process == "MonForge"' > "$OUT/system-log.txt" 2>&1 || true
    echo "---- app output ----"
    tail -n 80 "$OUT/stdout.txt" "$OUT/stderr.txt" 2>/dev/null || true
    echo "---- system log (tail) ----"
    tail -n 80 "$OUT/system-log.txt" || true
}
trap report EXIT

xcrun simctl boot "$udid" || true
xcrun simctl bootstatus "$udid" -b
xcrun simctl install "$udid" "$APP"

pid() {
    xcrun simctl spawn "$udid" launchctl list | awk -v b="$BUNDLE" '$3 ~ b {print $1}'
}

SIMCTL_CHILD_MONFORGE_AUTOSTART=1 xcrun simctl launch \
    --stdout="$OUT/stdout.txt" --stderr="$OUT/stderr.txt" "$udid" "$BUNDLE"
sleep 40
first=$(pid)
[ -n "$first" ] && [ "$first" != "-" ] || { echo "the app is not running" >&2; exit 1; }
xcrun simctl io "$udid" screenshot "$OUT/1-adventure.png"

# Lifecycle: another app to the front (saves on WillSuspend), then back.
xcrun simctl launch "$udid" com.apple.Preferences
sleep 8
data=$(xcrun simctl get_app_container "$udid" "$BUNDLE" data)
find "$data/Library" -type f | tee "$OUT/files.txt"
grep -q 'slot1.sav' "$OUT/files.txt"
xcrun simctl launch "$udid" "$BUNDLE"
sleep 10
xcrun simctl io "$udid" screenshot "$OUT/2-resumed.png"
[ "$(pid)" = "$first" ] || { echo "the app was restarted or died" >&2; exit 1; }

trap - EXIT
report
if grep -hE "panicked at" "$OUT/stdout.txt" "$OUT/stderr.txt" "$OUT/system-log.txt"; then
    echo "the app crashed" >&2
    exit 1
fi
echo "ios smoke test passed"
