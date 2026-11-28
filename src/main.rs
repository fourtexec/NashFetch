use crate::language::tr;
mod art;
mod brand;
mod btrfs;
mod cache;
mod charts;
mod details;
mod effects;
mod language;
mod logos;
mod motif;
mod platform;
mod scenes;
mod settings;
mod stats;
mod ui;
mod wall_clock;

use art::Theme;
use clap::Parser;
use image::imageops::FilterType;
use stats::{Snapshot, Usage};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Parser)]
#[command(version, about = "Linux system snapshot with terminal pixel art")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    /// Interface language (auto follows the system locale)
    #[arg(long, value_enum)]
    lang: Option<language::Language>,
    /// Print the NashFetch logo and exit
    #[arg(long, conflicts_with_all=["json","image","no_art"])]
    logo: bool,
    /// Export raw metrics as JSON
    #[arg(long, conflicts_with = "image")]
    json: bool,
    /// Measure CPU utilization over a 200 ms interval
    #[arg(long)]
    sample: bool,
    /// Print one snapshot and return to the shell
    #[arg(long, conflicts_with = "watch")]
    once: bool,
    /// Open the static interactive dashboard (default in a terminal)
    #[arg(long, alias = "interactive", conflicts_with = "json")]
    watch: bool,
    /// Show a PNG or JPEG in place of the built-in landscape
    #[arg(long, conflicts_with = "no_art", value_name = "FILE")]
    image: Option<PathBuf>,
    /// Landscape and heading palette
    #[arg(long, value_enum)]
    theme: Option<Theme>,
    /// Choose the illustration in the center of the dashboard
    #[arg(long, value_enum)]
    motif: Option<motif::Motif>,
    /// Select an ambient animation
    #[arg(long, value_enum)]
    animation: Option<settings::Effect>,
    /// Open the appearance and layout settings
    #[arg(long,conflicts_with_all=["json","once","logo","no_motion"])]
    settings: bool,
    /// Hide the illustration
    #[arg(long)]
    no_art: bool,
    /// Disable ANSI colors
    #[arg(long)]
    no_color: bool,
    /// Print the final frame immediately
    #[arg(long, hide = true)]
    no_motion: bool,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Rebuild the file-type cache for the disk chart
    RefreshCache,
}

fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] {
        if value < 1024.0 || unit == "PiB" {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    unreachable!()
}

fn capacity(u: &Usage) -> String {
    if u.total_bytes == 0 {
        return "0 B".into();
    }
    format!(
        "{} / {}  {:.0}%",
        size(u.used_bytes),
        size(u.total_bytes),
        100. * charts::fraction(u)
    )
}

fn rows(s: &Snapshot) -> Vec<String> {
    let mut rows = vec![format!(
        "{}@{}",
        s.user.as_deref().unwrap_or("?"),
        s.hostname.as_deref().unwrap_or("?")
    )];
    let mut row = |label: &str, value: Option<String>| {
        if let Some(text) = value {
            rows.push(format!("{label:<9} {text}"));
        }
    };
    row("OS", s.os.clone());
    row(
        "Kernel",
        s.kernel.as_ref().map(|k| format!("{k} ({})", s.arch)),
    );
    row(
        "Uptime",
        s.uptime_seconds
            .map(|n| format!("{}d {}h {}m", n / 86400, n / 3600 % 24, n / 60 % 60)),
    );
    row("Desktop", s.desktop.clone());
    row("Shell", s.shell.clone());
    row("CPU", s.cpu.clone());
    row(
        "Topology",
        s.logical_cpus.map(|threads| match s.physical_cores {
            Some(cores) => format!("{cores} cores / {threads} logical CPUs"),
            None => format!("{threads} logical CPUs"),
        }),
    );
    row("CPU busy", s.cpu_usage_percent.map(|n| format!("{n:.1}%")));
    row(
        "Load avg",
        s.load_avg
            .map(|[a, b, c]| format!("{a:.2}  {b:.2}  {c:.2}  (1/5/15m)")),
    );
    row("Memory", s.memory.as_ref().map(capacity));
    row("Swap", s.swap.as_ref().map(capacity));
    row(
        if platform::termux() {
            "Disk ~"
        } else {
            "Disk /"
        },
        s.root_disk.as_ref().map(capacity),
    );
    for volume in &s.btrfs {
        let mut text = format!(
            "{} · {} {}",
            volume.mount,
            size(volume.available_bytes),
            tr("доступно", "available")
        );
        if let Some(free) = volume.estimated_free_bytes {
            text.push_str(&format!(
                " · {} {}",
                size(free),
                tr("оценка", "estimated free")
            ));
        }
        row("Btrfs", Some(text));
        if let (Some(used), Some(total)) = (volume.device_used_bytes, volume.device_bytes) {
            row(
                "Btrfs dev",
                Some(format!(
                    "{} / {} · {}",
                    size(used),
                    size(total),
                    tr("физически", "physical")
                )),
            );
        }
    }
    rows
}

fn fit(text: &str, width: usize) -> String {
    let mut result = String::new();
    let mut used = 0;
    for c in text.chars().filter(|c| !c.is_control()) {
        let w = c.width().unwrap_or(0);
        if used + w > width {
            while used >= width && !result.is_empty() {
                used -= result.pop().unwrap().width().unwrap_or(0);
            }
            if width > 0 {
                result.push('…');
            }
            break;
        }
        result.push(c);
        used += w;
    }
    result
}

fn tint(text: &str, theme: Theme, color: bool) -> String {
    if !color {
        return text.into();
    }
    let [r, g, b] = theme.accent();
    format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m")
}

fn illustration(img: &image::DynamicImage, w: u32, h: u32, color: bool) -> (usize, Vec<String>) {
    let rgba = img.resize(w, h, FilterType::Triangle).to_rgba8();
    let rgb = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| ((c as u16 * a as u16 + 25 * (255 - a as u16)) / 255) as u8))
    });
    (rgb.width() as usize, art::lines(&rgb, color))
}

struct Dashboard {
    info: Vec<String>,
    icons: Vec<(String, image::DynamicImage)>,
    custom: Option<image::DynamicImage>,
    color: bool,
    art: bool,
    prefs: settings::Settings,
}
struct Layout {
    lines: Vec<String>,
    chart_x: usize,
    chart_y: usize,
    diameter: usize,
}

impl Dashboard {
    fn visible_info(&self) -> Vec<&String> {
        self.info
            .iter()
            .enumerate()
            .filter(|(i, row)| {
                if *i == 0 {
                    return true;
                }
                match row.split_whitespace().next().unwrap_or("") {
                    "CPU" | "Topology" | "Load" => self.prefs.cpu,
                    "Memory" | "Disk" | "Swap" | "Btrfs" => self.prefs.storage,
                    _ => self.prefs.system,
                }
            })
            .map(|(_, r)| r)
            .collect()
    }

    fn layout(&self, s: &Snapshot, width: usize, height: usize) -> Layout {
        let mut header = if self.art && self.prefs.logo {
            brand::centered(width, height.saturating_sub(15).clamp(1, 6), self.color)
        } else {
            Vec::new()
        };
        if self.art {
            let room = height.saturating_sub(header.len() + 16).min(8);
            header.extend(motif::centered(&self.prefs, width, room, self.color));
        }
        let height = height.saturating_sub(header.len());
        let wide = width >= 56 && self.prefs.charts;
        let diameter = if wide {
            (width / 3)
                .clamp(20, 42)
                .min(height.saturating_sub(3).saturating_mul(2).max(10))
        } else {
            width.min(28)
        };
        let d = (diameter / 2 * 2).max(2);
        let left = if wide {
            width.saturating_sub(d + 2)
        } else {
            width
        };
        let info = self.visible_info();
        let beside = left >= 68;
        let art_height = if beside {
            (height.saturating_sub(2) * 2 / self.icons.len().max(1)).clamp(6, 28)
        } else {
            height.saturating_sub(info.len() + 1).clamp(3, 13) * 2
        };
        let mut images = Vec::new();
        if let Some(img) = &self.custom
            && self.prefs.icons
        {
            images.push(illustration(
                img,
                left.clamp(1, 32) as u32,
                art_height as u32,
                self.color,
            ));
        } else if self.art && self.prefs.icons {
            for (_, img) in &self.icons {
                let w = (left / self.icons.len()).saturating_sub(2).clamp(1, 32);
                images.push(logos::render(img, w as u32, art_height as u32, self.color));
            }
            if images.is_empty() {
                let n = left.clamp(1, 24) as u32;
                images.push((
                    n as usize,
                    art::lines(
                        &art::landscape(self.prefs.theme, n, art_height as u32),
                        self.color,
                    ),
                ));
            }
        }
        let mut logo_rows = Vec::new();
        if beside {
            for (w, rows) in images {
                logo_rows.extend(rows.into_iter().map(|s| (s, w)));
            }
        } else {
            let n = images.iter().map(|(_, r)| r.len()).max().unwrap_or(0);
            for y in 0..n {
                let mut line = String::new();
                let mut cols = 0;
                for (w, rows) in &images {
                    if cols > 0 {
                        line.push_str("  ");
                        cols += 2;
                    }
                    if let Some(row) = rows.get(y) {
                        line.push_str(row);
                    } else {
                        line.push_str(&" ".repeat(*w));
                    }
                    cols += w;
                }
                logo_rows.push((line, cols));
            }
        }
        let margin = if beside {
            logo_rows.iter().map(|(_, w)| *w + 2).max().unwrap_or(0)
        } else {
            0
        };
        let mut block = Vec::new();
        if !beside {
            block.append(&mut logo_rows);
        }
        for i in 0..info.len().max(logo_rows.len()) {
            let (mut line, w) = logo_rows.get(i).cloned().unwrap_or_default();
            line.push_str(&" ".repeat(margin.saturating_sub(w)));
            let raw = info.get(i).map(|s| s.as_str()).unwrap_or("");
            let symbol = if self.art && self.prefs.icons && i > 0 {
                match raw.split_whitespace().next() {
                    Some("OS") => "◈ ",
                    Some("Kernel") => "⚙ ",
                    Some("Uptime") => "◷ ",
                    Some("Desktop") => "▣ ",
                    Some("Shell") => "❯ ",
                    Some("CPU") => "▦ ",
                    Some("Topology") => "⋈ ",
                    Some("Load") => "∿ ",
                    Some("Memory") => "▥ ",
                    Some("Swap") => "⇄ ",
                    Some("Disk" | "Btrfs") => "▤ ",
                    _ => "",
                }
            } else {
                ""
            };
            let text = fit(&format!("{symbol}{raw}"), left.saturating_sub(margin));
            let cols = margin + text.width();
            if i == 0 {
                line.push_str(&tint(&text, self.prefs.theme, self.color));
            } else {
                line.push_str(&text);
            }
            block.push((line, cols));
        }
        let chart = if self.prefs.charts {
            charts::draw(s, d, self.color)
        } else {
            Vec::new()
        };
        // Place the panorama in unused rows. In shorter wide layouts the
        // left column can have room even when the chart reaches the footer.
        let usable = height.saturating_sub(1);
        let content_height = if wide {
            block.len().max(chart.len())
        } else {
            block.len() + chart.len()
        };
        let spare = usable.saturating_sub(content_height);
        let show_scene = self.art && self.prefs.scene && width >= 32;
        if show_scene && spare < 6 && wide && left >= 32 {
            let rows = usable.saturating_sub(block.len() + 1).min(16);
            if rows >= 5 {
                block.resize(usable - rows, (String::new(), 0));
                block.extend(
                    scenes::panorama(self.prefs.theme, left, rows, self.color)
                        .into_iter()
                        .map(|line| (line, left)),
                );
            }
        }
        let x = if wide { width - d } else { 0 };
        let y = header.len() + if wide { 0 } else { block.len() };
        let mut lines = header;
        if wide {
            for i in 0..block.len().max(chart.len()) {
                let (mut line, w) = block.get(i).cloned().unwrap_or_default();
                if let Some(r) = chart.get(i) {
                    line.push_str(&" ".repeat(x.saturating_sub(w)));
                    line.push_str(r);
                }
                lines.push(line);
            }
        } else {
            lines.extend(block.into_iter().map(|(s, _)| s));
            lines.extend(chart);
        }
        if show_scene && spare >= 6 {
            let rows = (spare - 1).min(19);
            lines.resize_with(lines.len() + spare - rows, String::new);
            lines.extend(scenes::panorama(self.prefs.theme, width, rows, self.color));
        }
        Layout {
            lines,
            chart_x: x,
            chart_y: y,
            diameter: d,
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    args.lang.unwrap_or_default().activate();
    if matches!(args.command, Some(Command::RefreshCache)) {
        cache::refresh(&std::sync::atomic::AtomicBool::new(false), true)?;
        return Ok(());
    }

    let mut out = io::BufWriter::new(io::stdout().lock());
    let tty = io::stdout().is_terminal();
    let capable = tty && env::var("TERM").as_deref() != Ok("dumb");
    if args.json {
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&Snapshot::collect(args.sample))?
        )?;
        out.flush()?;
        return Ok(());
    }
    let mut prefs = settings::Settings::load()?;
    if let Some(lang) = args.lang {
        prefs.language = lang;
    }
    prefs.language.activate();
    if let Some(theme) = args.theme {
        prefs.theme = theme;
    }
    if let Some(motif) = args.motif {
        prefs.motif = motif;
    }
    if let Some(animation) = args.animation {
        prefs.animation = animation;
    }
    if args.settings && !(capable && io::stdin().is_terminal()) {
        return Err(tr(
            "Для настроек нужен интерактивный терминал",
            "Settings require an interactive terminal",
        )
        .into());
    }
    if args.logo {
        let width = if tty {
            crossterm::terminal::size()
                .map(|(w, _)| usize::from(w))
                .unwrap_or(80)
        } else {
            80
        };
        for line in brand::centered(
            width,
            9,
            capable && !args.no_color && env::var_os("NO_COLOR").is_none(),
        ) {
            if capable && !args.no_color && env::var_os("NO_COLOR").is_none() {
                writeln!(out, "{}\x1b[0m", prefs.theme.styled(&line, true))?;
            } else {
                writeln!(out, "{line}")?;
            }
        }
        out.flush()?;
        return Ok(());
    }
    let s = Snapshot::collect(args.sample);
    {
        let custom = args
            .image
            .as_ref()
            .map(|p| image::open(p).map_err(|e| format!("{}: {e}", p.display())))
            .transpose()?;
        let mut view = Dashboard {
            icons: if tty && !args.no_art && custom.is_none() {
                logos::discover(s.shell.as_deref(), &prefs.hidden_icons)
            } else {
                Vec::new()
            },
            info: rows(&s),
            custom,
            prefs,
            art: !args.no_art,
            color: capable && !args.no_color && env::var_os("NO_COLOR").is_none(),
        };
        if capable && io::stdin().is_terminal() && !args.once && !args.no_motion {
            if platform::termux() {
                platform::daily_update();
                cache::warm_termux();
            }
            return Ok(ui::open(&mut out, &mut view, &s, args.settings)?);
        }
        if tty {
            let (w, h) = crossterm::terminal::size().unwrap_or((80, 24));
            for line in view.layout(&s, w.into(), h.into()).lines {
                if view.color {
                    writeln!(out, "{}\x1b[0m", view.prefs.theme.styled(&line, true))?;
                } else {
                    writeln!(out, "{line}")?;
                }
            }
            if view.prefs.clock && w >= 18 {
                writeln!(
                    out,
                    "{:>width$}",
                    wall_clock::local(),
                    width = usize::from(w)
                )?;
            }
        } else {
            if let Some(img) = &view.custom {
                for line in illustration(img, 30, 24, false).1 {
                    writeln!(out, "{line}")?;
                }
            }
            for line in view.visible_info() {
                writeln!(out, "{}", fit(line, usize::MAX))?;
            }
        }
    }
    out.flush()?;
    Ok(())
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("nashfetch: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
