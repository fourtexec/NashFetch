use crate::language::tr;
use clap::ValueEnum;
use image::{Rgb, RgbImage};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    Dusk,
    Glacier,
}

impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => tr("Тёмная", "Dark"),
            Self::Light => tr("Светлая", "Light"),
            Self::Dusk => tr("Закат", "Dusk"),
            Self::Glacier => tr("Ледник", "Glacier"),
        }
    }
    pub fn base(self, color: bool) -> &'static str {
        if !color {
            return "";
        }
        match self {
            Self::Dark => "\x1b[38;2;222;233;242;48;2;17;22;32m",
            Self::Light => "\x1b[38;2;35;50;67;48;2;245;246;241m",
            Self::Dusk => "\x1b[38;2;252;226;211;48;2;44;28;43m",
            Self::Glacier => "\x1b[38;2;204;242;242;48;2;13;39;51m",
        }
    }
    pub fn styled(self, line: &str, color: bool) -> String {
        if !color {
            return line.into();
        }
        let text = if self == Self::Light {
            line.replace("226;241;250", "35;50;67")
                .replace("64;218;207", "0;110;105")
                .replace("99;218;204", "0;104;93")
                .replace("255;166;103", "157;67;10")
        } else {
            line.into()
        };
        format!(
            "{}{}",
            self.base(true),
            text.replace("\x1b[0m", self.base(true))
        )
    }
    pub fn accent(self) -> [u8; 3] {
        match self {
            Self::Dark => [108, 220, 202],
            Self::Light => [12, 91, 111],
            Self::Dusk => [255, 170, 119],
            Self::Glacier => [113, 223, 205],
        }
    }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f32 * (1.0 - t) + b[i] as f32 * t) as u8)
}

pub fn landscape(theme: Theme, width: u32, height: u32) -> RgbImage {
    let (sky, horizon, light, far, near, water) = match theme {
        Theme::Dusk | Theme::Dark => (
            [48, 32, 78],
            [245, 135, 112],
            [255, 216, 149],
            [143, 78, 114],
            [63, 49, 91],
            [75, 65, 113],
        ),
        Theme::Glacier | Theme::Light => (
            [12, 37, 68],
            [98, 198, 190],
            [206, 252, 222],
            [76, 137, 157],
            [33, 76, 105],
            [36, 104, 129],
        ),
    };
    RgbImage::from_fn(width, height, |col, row| {
        let x = (col as f32 + 0.5) / width as f32;
        let y = (row as f32 + 0.5) / height as f32;
        let ridge = |peak: f32, top: f32, slope: f32| top + (x - peak).abs() * slope;
        let rear = ridge(0.24, 0.36, 0.92).min(ridge(0.66, 0.44, 0.66));
        let front = ridge(0.02, 0.53, 0.6).min(ridge(0.89, 0.47, 0.72));
        let sun_dx = (x - 0.66) * width as f32 / height as f32;
        let color = if y > 0.73 {
            let wave = (col * 13 + row * 7 + row / 3) % 17;
            if (x - 0.66).abs() < (0.76 - y).abs() * 0.55 + 0.035 && wave < 11 {
                mix(water, light, 0.64)
            } else {
                mix(water, near, if wave < 3 { 0.16 } else { y * 0.72 })
            }
        } else if y >= front {
            mix(near, far, if x < 0.89 && x > 0.4 { 0.19 } else { 0.0 })
        } else if y >= rear {
            if y < rear + 0.045 && rear < 0.47 {
                mix(far, light, 0.66)
            } else {
                far
            }
        } else if sun_dx * sun_dx + (y - 0.30).powi(2) < 0.14_f32.powi(2) {
            light
        } else if y < 0.27 && (col * 127 + row * 73 + col * row) % 113 == 9 {
            mix(sky, light, 0.77)
        } else {
            mix(sky, horizon, (y / 0.73).min(1.0))
        };
        Rgb(color)
    })
}

pub fn lines(image: &RgbImage, color: bool) -> Vec<String> {
    (0..image.height())
        .step_by(2)
        .map(|y| {
            let mut line = String::new();
            for x in 0..image.width() {
                let [r, g, b] = image.get_pixel(x, y).0;
                let [u, v, w] = image.get_pixel(x, (y + 1).min(image.height() - 1)).0;
                if color {
                    write!(line, "\x1b[38;2;{r};{g};{b};48;2;{u};{v};{w}m▀").unwrap();
                } else {
                    let luma = (54 * (r as usize + u as usize)
                        + 183 * (g as usize + v as usize)
                        + 19 * (b as usize + w as usize))
                        / 512;
                    line.push(b" .:-=+*#%@"[luma * 9 / 255] as char);
                }
            }
            if color {
                line.push_str("\x1b[0m");
            }
            line
        })
        .collect()
}
