# NashFetch

![NashFetch terminal logo](assets/nashfetch.png)

An interactive Linux system dashboard written in Rust. Click the outer memory ring to inspect processes by RSS or the inner disk ring to browse allocated space by file extension.

## Install

On x86-64 or ARM64 Linux with wget, tar, flock and GNU coreutils:

```sh
wget -qO- https://raw.githubusercontent.com/fourtexec/NashFetch/main/install.sh | sh
nashfetch --lang en
```

If the release download fails, the installer retries from the repository’s release-assets branch on raw.githubusercontent.com. The installer verifies the release archive against its published SHA-256 checksum and installs the executable in `~/.local/bin`. Add that directory to your PATH if needed. With user systemd available it enables background disk indexing and daily stable-release updates. Disable updates with `systemctl --user disable --now nashfetch-update.timer`. Run a manual check with `~/.local/share/nashfetch/update.sh --update`.

## Termux on Android

Use the same install command on an ARM64 phone or x86-64 emulator running Android 7 or later. Install missing tools with `pkg install wget tar coreutils util-linux`. The installer selects the native Android build and places a launcher in `$PREFIX/bin`. Run `nashfetch` or `nashfetch --once`.

The disk ring measures the filesystem containing your Termux home. The extension breakdown covers accessible files inside your home directory. Android may restrict process lists and CPU counters. Opening the dashboard warms the home-directory cache in the background if it is missing or more than 12 hours old. Rebuild it manually with `nashfetch refresh-cache`. Opening the interactive dashboard checks for updates in the background at most once per day. Set `NASHFETCH_NO_AUTOUPDATE=1` to disable this, or run `sh ~/.local/share/nashfetch/update.sh --update` manually.

## Controls

Press **1** for memory, **2** for disk, **S** for settings, **Esc** to return, and **Q** to quit. Use the arrow keys to adjust settings and **Enter** to save them. Choose a theme, a scene, an animation and which metrics to display. Settings are stored in `$XDG_CONFIG_HOME/nashfetch/config.json` or `~/.config/nashfetch/config.json`.

The interface follows the system locale. Use `--lang en` or `--lang ru` for one run or select a language in settings. For a single snapshot use `--once`; for raw metrics use `--json`. Add `--sample` for CPU utilization. Run `nashfetch --help` for all options.

## Icons, clock and Btrfs

The bundled catalog covers 84 distribution, desktop and shell icons, plus the separate Termux launcher and Nash mark. Custom PNGs take precedence. See the [artwork credits and licenses](assets/icons/NOTICE.md). The bottom-right clock displays local time. Choose a center emblem in settings or try `nashfetch --motif tree --animation snow` and `nashfetch --motif gta-vi --theme dusk`.

To hide individual sidebar icons, add `"hidden_icons": ["nash", "gnome"]` to the NashFetch configuration. Icon names are case-insensitive.

Mounted Btrfs filesystems have a dedicated available-space readout. When btrfs-progs is installed, the dashboard also reports estimated logical free space and physical device usage. Subvolume mounts of the same device are grouped. Read the `btrfs` array in JSON for byte counts.

## Build

```sh
cargo build --release --locked
cargo test --locked
```

[MIT license](LICENSE) · [Русская документация](README.md)
