#!/bin/sh
set -eu
arch=$1
platform=${2:-linux}
case "$platform" in
    linux) target=$arch-unknown-linux-musl ;;
    android) target=$arch-linux-android ;;
    *) exit 2 ;;
esac
cargo build --target "$target" --release --locked
mkdir -p dist
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "target/$target/release/nashfetch" install.sh systemd/nashfetch-* LICENSE "$tmp/"
archive=nashfetch-$platform-$arch.tar.gz
tar -czf "dist/$archive" -C "$tmp" nashfetch install.sh nashfetch-cache.service nashfetch-cache.timer nashfetch-update.service nashfetch-update.timer LICENSE
(cd dist && sha256sum "$archive" > "$archive.sha256")
