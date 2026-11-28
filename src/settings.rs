use crate::art::Theme;
use crate::language::tr;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    #[default]
    Off,
    Snow,
    Matrix,
    Leaves,
    Halloween,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: crate::language::Language,
    pub theme: Theme,
    pub clock: bool,
    pub motif: crate::motif::Motif,
    pub animation: Effect,
    pub speed: u8,
    pub density: u8,
    pub logo: bool,
    pub icons: bool,
    pub hidden_icons: Vec<String>,
    pub charts: bool,
    pub system: bool,
    pub cpu: bool,
    pub storage: bool,
    pub scene: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            theme: Theme::Dark,
            clock: true,
            motif: Default::default(),
            animation: Effect::Off,
            speed: 3,
            density: 3,
            logo: true,
            icons: true,
            hidden_icons: Vec::new(),
            charts: true,
            system: true,
            cpu: true,
            storage: true,
            scene: true,
        }
    }
}
fn path() -> io::Result<PathBuf> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .ok_or_else(|| {
            io::Error::other(tr(
                "не задан каталог настроек",
                "No configuration directory configured",
            ))
        })?;
    Ok(root.join("nashfetch/config.json"))
}

fn cycle<T: Copy + PartialEq>(value: &mut T, values: &[T], step: isize) {
    let i = values.iter().position(|v| v == value).unwrap_or(0) as isize;
    *value = values[(i + step).rem_euclid(values.len() as isize) as usize];
}
impl Settings {
    pub fn load() -> io::Result<Self> {
        let mut s: Self = match fs::read(path()?) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::other(format!("config.json: {e}")))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        s.speed = s.speed.clamp(1, 5);
        s.density = s.density.clamp(1, 5);
        Ok(s)
    }
    pub fn save(&self) -> io::Result<()> {
        let path = path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
    pub fn items(&self) -> [(&'static str, String); 14] {
        let toggle = |v| {
            if v {
                tr("Вкл", "On").into()
            } else {
                tr("Выкл", "Off").into()
            }
        };
        [
            (tr("Тема", "Theme"), self.theme.label().into()),
            (
                tr("Эффект", "Effect"),
                match self.animation {
                    Effect::Off => tr("Выкл", "Off"),
                    Effect::Snow => tr("Снег", "Snow"),
                    Effect::Matrix => tr("Матрица", "Matrix"),
                    Effect::Leaves => tr("Листва", "Leaves"),
                    Effect::Halloween => tr("Хэллоуин", "Halloween"),
                }
                .into(),
            ),
            (tr("Скорость", "Speed"), format!("{} / 5", self.speed)),
            (tr("Плотность", "Density"), format!("{} / 5", self.density)),
            (tr("Логотип NashFetch", "NashFetch logo"), toggle(self.logo)),
            (tr("Системные иконки", "System icons"), toggle(self.icons)),
            (tr("Диаграмма", "Chart"), toggle(self.charts)),
            (tr("Система", "System"), toggle(self.system)),
            (tr("Процессор", "CPU"), toggle(self.cpu)),
            (tr("Память и диск", "Memory and disk"), toggle(self.storage)),
            (tr("Мини-сцена темы", "Theme scene"), toggle(self.scene)),
            (
                tr("Язык", "Language"),
                match self.language {
                    crate::language::Language::Auto => tr("Авто", "Auto"),
                    crate::language::Language::Ru => "Русский",
                    crate::language::Language::En => "English",
                }
                .into(),
            ),
            (tr("Часы", "Clock"), toggle(self.clock)),
            (
                tr("Центральный знак", "Center emblem"),
                self.motif.label().into(),
            ),
        ]
    }
    pub fn change(&mut self, index: usize, step: isize) {
        match index {
            0 => cycle(&mut self.theme, Theme::value_variants(), step),
            1 => cycle(&mut self.animation, Effect::value_variants(), step),
            2 => cycle(&mut self.speed, &[1, 2, 3, 4, 5], step),
            3 => cycle(&mut self.density, &[1, 2, 3, 4, 5], step),
            4 => self.logo = !self.logo,
            5 => self.icons = !self.icons,
            6 => self.charts = !self.charts,
            7 => self.system = !self.system,
            8 => self.cpu = !self.cpu,
            9 => self.storage = !self.storage,
            10 => self.scene = !self.scene,
            11 => cycle(
                &mut self.language,
                crate::language::Language::value_variants(),
                step,
            ),
            12 => self.clock = !self.clock,
            13 => cycle(&mut self.motif, crate::motif::Motif::value_variants(), step),
            _ => {}
        }
    }
}
