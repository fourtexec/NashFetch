use image::DynamicImage;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn icon_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
}

fn load_icon(names: &[&str], extra: Option<&str>) -> Option<DynamicImage> {
    let mut dirs = Vec::new();
    if let Some(home) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    {
        dirs.push(home);
    }
    dirs.extend(
        env::split_paths(
            &env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
        )
        .filter(|p| p.is_absolute()),
    );
    for dir in dirs {
        for name in names.iter().copied().filter(|s| icon_name(s)) {
            let filename = format!("{name}.png");
            for sub in [
                "nashfetch/logos",
                "pixmaps",
                "icons/hicolor/256x256/apps",
                "icons/hicolor/128x128/apps",
                "icons/hicolor/64x64/apps",
                "icons/hicolor/48x48/apps",
                "icons/Yaru/48x48/apps",
            ] {
                if let Ok(img) = image::open(dir.join(sub).join(&filename)) {
                    return Some(img);
                }
            }
        }
        if let Some(path) = extra
            && let Ok(img) = image::open(dir.join(path))
        {
            // Yaru ships the white Ubuntu mark on an orange rectangular banner.
            // Recover its coverage from the blue channel, then tint the mark itself.
            let mut mark = img.to_rgba8();
            for p in mark.pixels_mut() {
                let coverage = u32::from(p[2].saturating_sub(32)) * u32::from(p[3]) / 223;
                *p = image::Rgba([233, 84, 32, coverage as u8]);
            }
            return Some(DynamicImage::ImageRgba8(mark));
        }
    }
    None
}

fn builtin(id: &str) -> Option<DynamicImage> {
    let id = match id {
        "arch" => "archlinux",
        "rhel" => "redhat",
        "rocky" => "rocky-linux",
        "raspbian" => "raspberry-pi",
        "opensuse-leap" => "leap",
        "opensuse-tumbleweed" => "tumbleweed",
        "endeavouros" => "endeavour",
        "guix" => "gnu-guix",
        "pop" => "pop-os",
        "kali" => "kali-linux",
        "neon" => "kde-neon",
        "mx" => "mxlinux",
        "qubes" => "qubesos",
        "vanillaos" => "vanilla",
        "plasma" | "kde" => "kde-plasma",
        "pwsh" => "powershell",
        "nushell" => "nu",
        "nash" => return image::load_from_memory(include_bytes!("../assets/nash-mark.png")).ok(),
        "termux" => {
            return image::load_from_memory(include_bytes!("../assets/icons/termux.png")).ok();
        }
        other => other,
    };
    let index = include_str!("../assets/icons/catalog.txt")
        .lines()
        .position(|name| name == id)? as u32;
    static SHEET: std::sync::LazyLock<DynamicImage> = std::sync::LazyLock::new(|| {
        image::load_from_memory(include_bytes!("../assets/icons/catalog.png"))
            .expect("embedded icon sheet")
    });
    Some(SHEET.crop_imm(index % 8 * 64, index / 8 * 64, 64, 64))
}

pub fn discover(shell: Option<&str>, hidden: &[String]) -> Vec<(String, DynamicImage)> {
    let release = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let field = |key: &str| {
        release
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or("")
            .trim_matches(['"', '\''])
    };
    let id = if crate::platform::termux() {
        "termux"
    } else {
        field("ID=")
    };
    let mut logos = Vec::new();
    if let Some(img) = load_icon(
        &[id, field("LOGO="), &format!("distributor-logo-{id}")],
        (id == "ubuntu").then_some("icons/Yaru/256x256/places/start-here.png"),
    )
    .or_else(|| builtin(id))
    .or_else(|| field("ID_LIKE=").split_whitespace().find_map(builtin))
    .or_else(|| builtin("tux"))
    {
        logos.push((id.to_owned(), img));
    }
    if let Some(name) = shell.and_then(|s| Path::new(s).file_name()?.to_str())
        && let Some(img) = load_icon(&[name], None)
            .or_else(|| builtin(name))
            .or_else(|| builtin("terminal"))
    {
        logos.push((name.into(), img));
    }
    if let Ok(desktop) = env::var("XDG_CURRENT_DESKTOP") {
        for name in desktop.to_lowercase().split(':').rev() {
            if let Some(img) = builtin(name) {
                if name != id {
                    logos.push((name.into(), img));
                }
                break;
            }
        }
    }
    logos.retain(|(name, _)| !hidden.iter().any(|id| id.eq_ignore_ascii_case(name)));
    logos
}

// Strip transparent icon-theme padding before sampling the mark.
pub fn render(img: &DynamicImage, w: u32, h: u32, color: bool) -> (usize, Vec<String>) {
    let pixels = img.to_rgba8();
    let (mut left, mut top, mut right, mut bottom) = (pixels.width(), pixels.height(), 0, 0);
    for (x, y, p) in pixels.enumerate_pixels() {
        if p[3] > 24 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    if left > right || top > bottom {
        return (0, Vec::new());
    }
    let crop = img.crop_imm(left, top, right - left + 1, bottom - top + 1);
    let pixels = crop
        .resize(w, h, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut lines = Vec::new();
    for y in (0..pixels.height()).step_by(2) {
        let mut line = String::new();
        for x in 0..pixels.width() {
            let [r, g, b, a] = pixels.get_pixel(x, y).0;
            let [u, v, w, z] = pixels
                .get_pixel_checked(x, y + 1)
                .map(|p| p.0)
                .unwrap_or([0; 4]);
            let glyph = match (a > 64, z > 64) {
                (false, false) => " ".into(),
                (true, true) if color && [r, g, b] == [u, v, w] => {
                    format!("\x1b[38;2;{r};{g};{b}m█\x1b[0m")
                }
                (true, true) if color => format!("\x1b[38;2;{r};{g};{b};48;2;{u};{v};{w}m▀\x1b[0m"),
                (true, false) if color => format!("\x1b[38;2;{r};{g};{b}m▀\x1b[0m"),
                (false, true) if color => format!("\x1b[38;2;{u};{v};{w}m▄\x1b[0m"),
                _ => {
                    let luma = (u32::from(r)
                        + u32::from(g) * 2
                        + u32::from(b)
                        + u32::from(u)
                        + u32::from(v) * 2
                        + u32::from(w))
                        / 8;
                    ["░", "▒", "▓", "█"][(luma / 64) as usize].into()
                }
            };
            line.push_str(&glyph);
        }
        lines.push(line);
    }
    (pixels.width() as usize, lines)
}
