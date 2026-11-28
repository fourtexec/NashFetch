#!/usr/bin/env bash
# Run the Android executable on an x86-64 virtual device in a hosted Linux runner.
set -euo pipefail
sdk=${ANDROID_HOME:?}
export PATH="$sdk/platform-tools:$sdk/emulator:$sdk/cmdline-tools/latest/bin:$PATH"
image='system-images;android-30;google_apis;x86_64'
sdkmanager "$image" 'platform-tools' 'emulator' >/dev/null
export ANDROID_USER_HOME="$RUNNER_TEMP/nashfetch-android"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
avd_path="$ANDROID_AVD_HOME/nashfetch.avd"
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --force --name nashfetch --package "$image" --path "$avd_path"
test -f "$avd_path/config.ini"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-30\n' "$avd_path" > "$ANDROID_AVD_HOME/nashfetch.ini"
emulator -list-avds | grep -Fx nashfetch
sudo setfacl -m "u:$(id -un):rw" /dev/kvm
adb start-server
emulator -avd nashfetch -no-window -no-snapshot -no-audio -no-boot-anim -gpu software -memory 2048 -partition-size 1024 -port 5554 > "$RUNNER_TEMP/emulator.log" 2>&1 &
emulator_pid=$!
cleanup() {
    status=$?
    if ((status)); then tail -100 "$RUNNER_TEMP/emulator.log"; adb devices -l; df -h "$HOME"; fi
    kill "$emulator_pid" 2>/dev/null || true
}
trap cleanup EXIT
export ANDROID_SERIAL=emulator-5554
for i in {1..150}; do
    kill -0 "$emulator_pid"
    if [[ "$(timeout 4 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]]; then break; fi
    sleep 2
done
test "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1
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
# Exercise the normal mobile entry point with an actual Android pseudo-terminal.
python3 - "$device" <<'PY'
import os, select, subprocess, sys, time
root = sys.argv[1]
cmd = f"stty cols 45 rows 32; cd {root} && HOME={root}/home TERM=xterm-256color ./nashfetch --lang en"
with subprocess.Popen(["adb", "shell", "-tt", cmd], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as panel:
    def wait_for(text):
        deadline = time.monotonic() + 15
        received = bytearray()
        while time.monotonic() < deadline:
            if select.select([panel.stdout], [], [], 0.25)[0]:
                data = os.read(panel.stdout.fileno(), 65536)
                if not data:
                    break
                received.extend(data)
                if text.encode() in received:
                    return
        raise RuntimeError(f"Android TUI did not display {text!r}")
    try:
        wait_for("S settings")
        panel.stdin.write(b"2")
        panel.stdin.flush()
        wait_for("Home")
        panel.stdin.write(b"q")
        panel.stdin.flush()
        assert panel.wait(timeout=10) == 0
    finally:
        if panel.poll() is None:
            panel.kill()
PY
