use crate::language::tr;
use crate::stats::{Snapshot, Usage};
use std::f64::consts::TAU;

pub fn fraction(u: &Usage) -> f64 {
    if u.total_bytes == 0 {
        0.
    } else {
        (u.used_bytes as f64 / u.total_bytes as f64).clamp(0., 1.)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Metric {
    Ram,
    Disk,
}
impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ram => tr("ОЗУ", "RAM"),
            Self::Disk if crate::platform::termux() => tr("Диск ~", "Disk ~"),
            Self::Disk => tr("Диск /", "Disk /"),
        }
    }
    fn rgb(self) -> &'static str {
        match self {
            Self::Ram => "99;218;204",
            Self::Disk => "255;166;103",
        }
    }
    pub fn paint(self, text: &str, color: bool) -> String {
        if color {
            format!("\x1b[38;2;{}m{text}\x1b[0m", self.rgb())
        } else {
            text.into()
        }
    }
}

fn band(radius: f64) -> Option<Metric> {
    if (0.78..=0.98).contains(&radius) {
        Some(Metric::Ram)
    } else if (0.49..=0.69).contains(&radius) {
        Some(Metric::Disk)
    } else {
        None
    }
}

// Terminal cells are roughly twice as high as they are wide.
pub fn hit(d: usize, col: usize, row: usize) -> Option<Metric> {
    if col >= d {
        return None;
    }
    match row.checked_sub(d / 2) {
        Some(0) => Some(Metric::Ram),
        Some(1) => Some(Metric::Disk),
        Some(_) => None,
        None => band(
            ((2. * (col as f64 + 0.5) / d as f64 - 1.).powi(2)
                + (4. * (row as f64 + 0.5) / d as f64 - 1.).powi(2))
            .sqrt(),
        ),
    }
}

pub fn draw(s: &Snapshot, d: usize, color: bool) -> Vec<String> {
    let values = [s.memory.as_ref(), s.root_disk.as_ref()]
        .map(|u| u.filter(|u| u.total_bytes > 0).map(fraction));
    let mut lines = Vec::new();
    for row in 0..d / 2 {
        let mut line = String::new();
        for col in 0..d {
            let mut mask = 0;
            let mut ink = None;
            for (dx, column) in [[1, 2, 4, 64], [8, 16, 32, 128]].iter().enumerate() {
                for (dy, bit) in column.iter().enumerate() {
                    let x = (2 * col + dx) as f64 + 0.5 - d as f64;
                    let y = (4 * row + dy) as f64 + 0.5 - d as f64;
                    let Some(metric) = band(x.hypot(y) / d as f64) else {
                        continue;
                    };
                    let used =
                        x.atan2(-y).rem_euclid(TAU) < TAU * values[metric as usize].unwrap_or(0.);
                    if used || (dx + dy) % 2 == 0 {
                        mask |= bit;
                        if used {
                            ink = Some(metric);
                        }
                    }
                }
            }
            let glyph = if mask == 0 {
                ' '
            } else {
                char::from_u32(0x2800 + mask).unwrap()
            };
            if let Some(metric) = ink {
                line.push_str(&metric.paint(&glyph.to_string(), color));
            } else if color && mask != 0 {
                line.push_str(&format!("\x1b[38;2;102;109;129m{glyph}\x1b[0m"));
            } else {
                line.push(glyph);
            }
        }
        lines.push(line);
    }
    for (i, metric) in [Metric::Ram, Metric::Disk].into_iter().enumerate() {
        let pct = values[i]
            .map(|p| format!("{:.0}%", 100. * p))
            .unwrap_or_else(|| "—".into());
        lines.push(metric.paint(&format!("[{}] {}  {pct}", i + 1, metric.label()), color));
    }
    lines
}
