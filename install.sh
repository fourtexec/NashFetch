#!/bin/sh
set -eu

install_nashfetch() (
    mode=${1:-install}
    case "$mode" in install|--update|--daily) ;; *) echo "Usage: install.sh [--update]" >&2; exit 2 ;; esac
    [ "$(uname -s)" = Linux ] || { echo "NashFetch requires Linux." >&2; exit 1; }
    case "$(uname -m)" in
        x86_64|amd64) arch=x86_64 ;;
        aarch64|arm64) arch=aarch64 ;;
        *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
    esac
    platform=linux
    case "${PREFIX:-}" in */com.termux/files/usr) platform=android ;; esac
    if [ -n "${TERMUX_VERSION:-}" ]; then platform=android; fi
    if [ "$platform" = android ]; then
        : "${PREFIX:?Termux PREFIX must be set}"
        if ! command -v flock >/dev/null; then echo 'Install dependencies: pkg install util-linux' >&2; exit 1; fi
    fi
    repo=https://github.com/fourtexec/NashFetch/releases
    mirror=https://raw.githubusercontent.com/fourtexec/NashFetch/release-assets
    bin=$HOME/.local/bin
    share=$HOME/.local/share/nashfetch
    units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
    mkdir -p "$bin" "$share"
    exec 9>"$share/install.lock"
    if [ "$mode" = --daily ]; then
        flock -n 9 || exit 0
        if [ -f "$share/last-check" ] && [ -n "$(find "$share/last-check" -mmin -1440 -print)" ]; then exit 0; fi
        touch "$share/last-check"
    else
        flock 9
    fi
    tmp=$(mktemp -d "$bin/.nashfetch.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM
    download() {
        wget --https-only --no-verbose --timeout=12 --tries="$3" -O "$2" "$1"
    }
    fetch() {
        download "$1" "$3" 1 && return 0
        echo "Retrying via the NashFetch release mirror: $2" >&2
        download "$2" "$3" 3
    }
    fetch "$repo/latest/download/VERSION" "$mirror/VERSION" "$tmp/VERSION"
    version=$(cat "$tmp/VERSION")
    printf '%s\n' "$version" | grep -Exq '[0-9]+\.[0-9]+\.[0-9]+' || { echo "Invalid release version" >&2; exit 1; }
    if [ "$mode" != install ] && [ -x "$bin/nashfetch" ]; then
        current=$("$bin/nashfetch" --version)
        current=${current#nashfetch }
        if [ "$(printf '%s\n' "$current" "$version" | sort -V | tail -1)" = "$current" ]; then
            echo "NashFetch $current is up to date."
            exit 0
        fi
    fi
    asset=nashfetch-$platform-$arch.tar.gz
    # Cached latest-version responses may still point to a pre-Android release.
    case "$platform:$version" in android:1.0.0|android:1.0.1) asset=nashfetch-linux-$arch.tar.gz ;; esac
    url=$repo/download/v$version
    fallback=$mirror/v$version
    fetch "$url/$asset.sha256" "$fallback/$asset.sha256" "$tmp/checksum"
    (
        cd "$tmp"
        digest=$(awk -v name="$asset" '$2==name {print $1}' checksum)
        printf '%s\n' "$digest" | grep -Exq '[0-9a-f]{64}' || { echo "Invalid checksum for $asset" >&2; exit 1; }
        verify() { printf '%s  %s\n' "$digest" "$asset" | sha256sum -c -; }
        if ! download "$url/$asset" "$asset" 1 || ! verify; then
            echo "Retrying $asset via the NashFetch release mirror." >&2
            download "$fallback/$asset" "$asset" 3
            verify
        fi
        tar -xzf "$asset" nashfetch install.sh nashfetch-cache.service nashfetch-cache.timer nashfetch-update.service nashfetch-update.timer
        if tar -tzf "$asset" | grep -Fxq 'notices/NOTICE.md'; then
            tar -xzf "$asset" notices/NOTICE.md notices/font-logos.LICENSE notices/devicon.LICENSE notices/termux.LICENSE
        fi
        [ "$(./nashfetch --version)" = "nashfetch $version" ]
    )
    if [ -d "$tmp/notices" ]; then
        mkdir -p "$share/notices"
        install -m644 "$tmp"/notices/* "$share/notices/"
    fi
    install -m755 "$tmp/install.sh" "$share/update.sh.new"
    mv -f "$share/update.sh.new" "$share/update.sh"
    chmod 755 "$tmp/nashfetch"
    mv -f "$tmp/nashfetch" "$bin/nashfetch"
    if [ "$platform" = android ]; then
        mkdir -p "$PREFIX/bin"
        ln -sfn "$bin/nashfetch" "$PREFIX/bin/nashfetch"
        touch "$share/last-check"
        echo "Installed NashFetch $version for Termux. Run: nashfetch"
        return 0
    fi
    mkdir -p "$units"
    for name in nashfetch-cache.service nashfetch-cache.timer nashfetch-update.service nashfetch-update.timer; do
        install -m644 "$tmp/$name" "$units/$name.new"
        mv -f "$units/$name.new" "$units/$name"
    done
    if command -v systemctl >/dev/null && systemctl --user daemon-reload 2>/dev/null; then
        if [ "$mode" = install ]; then systemctl --user enable --now nashfetch-cache.timer nashfetch-update.timer; fi
    else
        echo "User systemd unavailable. To update manually: $share/update.sh --update"
    fi
    echo "Installed NashFetch $version in $bin"
    case ":${PATH:-}:" in *":$bin:"*) ;; *) echo 'Add $HOME/.local/bin to your PATH to run nashfetch.' ;; esac
)
install_nashfetch "$@"
