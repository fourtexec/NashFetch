#!/usr/bin/env bash
# Run the Android executable on an x86-64 virtual device in a hosted Linux runner.
set -euo pipefail
sdk=${ANDROID_HOME:?}
export PATH="$sdk/platform-tools:$sdk/emulator:$sdk/cmdline-tools/latest/bin:$PATH"
image='system-images;android-30;google_apis;x86_64'
sdkmanager "$image" 'platform-tools' 'emulator' >/dev/null
echo no | avdmanager create avd --force --name nashfetch --package "$image" >/dev/null
sudo setfacl -m "u:$(id -un):rw" /dev/kvm
emulator -avd nashfetch -no-window -no-snapshot -no-audio -gpu swiftshader_indirect -port 5554 > "$RUNNER_TEMP/emulator.log" 2>&1 &
emulator_pid=$!
trap 'kill "$emulator_pid" 2>/dev/null || true' EXIT
export ANDROID_SERIAL=emulator-5554
timeout 300 adb wait-for-device
for i in {1..120}; do
    if [[ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ]]; then break; fi
    sleep 2
done
device=/data/local/tmp/nashfetch-test
adb shell "mkdir -p $device/home"
adb push target/x86_64-linux-android/release/nashfetch "$device/nashfetch"
adb shell "chmod 755 $device/nashfetch && cd $device && HOME=$device/home ./nashfetch --json" > "$RUNNER_TEMP/snapshot.json"
python3 - "$RUNNER_TEMP/snapshot.json" <<'PY'
import json, sys
with open(sys.argv[1]) as source:
    data=json.load(source)
assert data['os'].startswith('Android') and data['root_disk']['total_bytes'] > 0
PY
adb shell "cd $device && HOME=$device/home ./nashfetch refresh-cache && test -s home/.cache/nashfetch/termux-home/file-types-v1.json"
adb shell -tt "stty cols 90 rows 28; cd $device && HOME=$device/home TERM=xterm-256color ./nashfetch --once --lang en" > "$RUNNER_TEMP/dashboard"
grep -a 'Android' "$RUNNER_TEMP/dashboard"
