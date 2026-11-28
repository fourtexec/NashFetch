#!/usr/bin/env bash
# CI smoke test against a disposable loop-backed Btrfs filesystem.
set -euo pipefail
image=$(mktemp)
mountpoint=$(mktemp -d)
cleanup() {
    if mountpoint -q "$mountpoint"; then sudo umount "$mountpoint"; fi
    rmdir "$mountpoint"
    unlink "$image"
}
trap cleanup EXIT
truncate -s 256M "$image"
mkfs.btrfs -q "$image"
sudo mount -o loop "$image" "$mountpoint"
sudo btrfs subvolume create "$mountpoint/snapshot-test" >/dev/null
"$1" --json | python3 -c '
import json, os, sys
path = sys.argv[1]
v, = [v for v in json.load(sys.stdin)["btrfs"] if v["mount"] == path]
fs = os.statvfs(path)
assert v["available_bytes"] == fs.f_bavail * fs.f_frsize > 0, v
assert 0 < v["device_used_bytes"] <= v["device_bytes"], v
assert 0 < v["estimated_free_bytes"] <= v["device_bytes"], v
' "$mountpoint"
