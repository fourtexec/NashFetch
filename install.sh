#!/bin/sh
set -eu

install_nashfetch() (
    mode=${1:-install}
    case "$mode" in install|--update) ;; *) echo "Usage: install.sh [--update]" >&2; exit 2 ;; esac
    [ "$(uname -s)" = Linux ] || { echo "NashFetch requires Linux." >&2; exit 1; }
    case "$(uname -m)" in
        x86_64|amd64) arch=x86_64 ;;
        aarch64|arm64) arch=aarch64 ;;
        *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
    esac
    repo=https://github.com/fourtexec/NashFetch/releases
    mirror=https://raw.githubusercontent.com/fourtexec/NashFetch/release-assets
    bin=$HOME/.local/bin
    share=$HOME/.local/share/nashfetch
    units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
    mkdir -p "$bin" "$share"
    exec 9>"$share/install.lock"
    flock 9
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
    if [ "$mode" = --update ] && [ -x "$bin/nashfetch" ]; then
        current=$("$bin/nashfetch" --version)
        current=${current#nashfetch }
        if [ "$(printf '%s\n' "$current" "$version" | sort -V | tail -1)" = "$current" ]; then
            echo "NashFetch $current is up to date."
            exit 0
        fi
    fi
    asset=nashfetch-linux-$arch.tar.gz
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
        [ "$(./nashfetch --version)" = "nashfetch $version" ]
    )
    mkdir -p "$units"
    install -m755 "$tmp/install.sh" "$share/update.sh.new"
    mv -f "$share/update.sh.new" "$share/update.sh"
    for name in nashfetch-cache.service nashfetch-cache.timer nashfetch-update.service nashfetch-update.timer; do
        install -m644 "$tmp/$name" "$units/$name.new"
        mv -f "$units/$name.new" "$units/$name"
    done
    chmod 755 "$tmp/nashfetch"
    mv -f "$tmp/nashfetch" "$bin/nashfetch"
    if command -v systemctl >/dev/null && systemctl --user daemon-reload 2>/dev/null; then
        if [ "$mode" = install ]; then systemctl --user enable --now nashfetch-cache.timer nashfetch-update.timer; fi
    else
        echo "User systemd unavailable. To update manually: $share/update.sh --update"
    fi
    echo "Installed NashFetch $version in $bin"
    case ":${PATH:-}:" in *":$bin:"*) ;; *) echo 'Add $HOME/.local/bin to your PATH to run nashfetch.' ;; esac
)
install_nashfetch "$@"
