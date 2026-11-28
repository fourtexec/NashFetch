use crate::{
    art::Theme,
    settings::{Effect, Settings},
};
use crossterm::{cursor::MoveTo, queue};
use std::io::{self, Write};
use unicode_width::UnicodeWidthChar;

#[derive(Default)]
pub struct Particles {
    previous: Vec<(u16, u16)>,
    spaces: Vec<Vec<bool>>,
    frame: u64,
}
impl Particles {
    // Build the paint mask only after a layout change. Never paint over text or pictures.
    pub fn reset(&mut self, lines: &[String], width: u16, height: u16) {
        self.previous.clear();
        self.spaces.clear();
        for y in 0..usize::from(height) {
            let mut row = vec![true; width.into()];
            let mut x: usize = 0;
            let mut escape = false;
            if let Some(line) = lines.get(y) {
                for c in line.chars() {
                    if c == '\x1b' {
                        escape = true;
                        continue;
                    }
                    if escape {
                        if c == 'm' {
                            escape = false;
                        }
                        continue;
                    }
                    let n = c.width().unwrap_or(0);
                    if c != ' ' {
                        let start = x.saturating_sub(1usize);
                        let end = (x + n + 1).min(row.len());
                        if start < end {
                            row[start..end].fill(false);
                        }
                    }
                    x += n;
                }
            }
            self.spaces.push(row);
        }
    }
    pub fn paint(&mut self, out: &mut impl Write, s: &Settings, color: bool) -> io::Result<()> {
        write!(out, "{}", s.theme.base(color))?;
        for (x, y) in self.previous.drain(..) {
            queue!(out, MoveTo(x, y))?;
            write!(out, " ")?;
        }
        let h = self.spaces.len();
        let w = self.spaces.first().map_or(0, Vec::len);
        if w < 2 || h == 0 || s.animation == Effect::Off {
            return Ok(());
        }
        let count = (w * h * usize::from(s.density) / 95).clamp(3, 360);
        let t = self.frame as usize;
        let light = s.theme == Theme::Light;
        for i in 0..count {
            let seed = (i as u32).wrapping_mul(2654435761).rotate_right(9) as usize;
            let step = t / (1 + seed % 3);
            let y = (seed / 31 + step) % (h + 5);
            let drift = match s.animation {
                Effect::Leaves => step / 2 + (step / 3 + i) % 4,
                Effect::Snow => (step / 4 + i) % 3,
                Effect::Halloween => step / 4,
                _ => 0,
            };
            let x = (seed % w + drift) % w;
            let trail = if s.animation == Effect::Matrix { 3 } else { 1 };
            for j in 0..trail {
                let Some(y) = y.checked_sub(j).filter(|v| *v < h) else {
                    continue;
                };
                let (glyph, ink) = match s.animation {
                    Effect::Off => unreachable!(),
                    Effect::Snow => (["·", "*", "❄"][seed % 3], if light { 25 } else { 153 }),
                    Effect::Matrix => (
                        ["0", "1"][(seed + j + step / 2) % 2],
                        if light {
                            [22, 28, 65][j]
                        } else {
                            [120, 41, 28][j]
                        },
                    ),
                    Effect::Leaves => (
                        ["❧", "❦", "∽"][(seed + step / 3) % 3],
                        if light {
                            [94, 28, 130][i % 3]
                        } else {
                            [179, 107, 173][i % 3]
                        },
                    ),
                    Effect::Halloween => (
                        ["/v\\", "☾", "+", "◆"][seed % 4],
                        if light {
                            [130, 91][i % 2]
                        } else {
                            [208, 141][i % 2]
                        },
                    ),
                };
                let n = unicode_width::UnicodeWidthStr::width(glyph);
                if x + n > w || !self.spaces[y][x..x + n].iter().all(|&b| b) {
                    continue;
                }
                queue!(out, MoveTo(x as u16, y as u16))?;
                if color {
                    write!(out, "\x1b[38;5;{ink}m")?;
                }
                write!(out, "{glyph}")?;
                self.previous
                    .extend((x..x + n).map(|col| (col as u16, y as u16)));
            }
        }
        self.frame += 1;
        write!(out, "{}", s.theme.base(color))?;
        out.flush()
    }
}
