use crate::{
    art::Theme,
    language::tr,
    logos,
    settings::{Effect, Settings},
};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motif {
    #[default]
    Auto,
    Tree,
    Pumpkins,
    Leaf,
    Car,
    GtaVi,
    Off,
}
impl Motif {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => tr("Авто", "Auto"),
            Self::Tree => tr("Новогодняя ёлка", "Holiday tree"),
            Self::Pumpkins => tr("Тыквы", "Pumpkins"),
            Self::Leaf => tr("Осенний лист", "Autumn leaf"),
            Self::Car => tr("Спорткар", "Sports car"),
            Self::GtaVi => "GTA VI",
            Self::Off => tr("Выкл", "Off"),
        }
    }
}
pub fn centered(p: &Settings, width: usize, rows: usize, color: bool) -> Vec<String> {
    let motif = match (p.motif, p.animation, p.theme) {
        (Motif::Auto, Effect::Snow, _) => Motif::Tree,
        (Motif::Auto, Effect::Halloween, _) => Motif::Pumpkins,
        (Motif::Auto, Effect::Leaves, _) => Motif::Leaf,
        (Motif::Auto, _, Theme::Glacier) => Motif::Tree,
        (Motif::Auto, _, Theme::Dusk) => Motif::GtaVi,
        (Motif::Auto, _, Theme::Light) => Motif::Leaf,
        (Motif::Auto, _, Theme::Dark) => Motif::Car,
        (choice, _, _) => choice,
    };
    if motif == Motif::Off || rows == 0 || width < 8 {
        return Vec::new();
    }
    let bytes: &[u8] = match motif {
        Motif::Tree => include_bytes!("../assets/motifs/tree.png"),
        Motif::Pumpkins => include_bytes!("../assets/motifs/pumpkins.png"),
        Motif::Leaf => include_bytes!("../assets/motifs/leaf.png"),
        Motif::Car => include_bytes!("../assets/motifs/car.png"),
        Motif::GtaVi => include_bytes!("../assets/motifs/gta-vi.png"),
        _ => return Vec::new(),
    };
    let img = image::load_from_memory(bytes).expect("embedded motif");
    let (w, lines) = logos::render(&img, width.min(40) as u32, (rows * 2) as u32, color);
    let pad = " ".repeat((width - w) / 2);
    lines
        .into_iter()
        .map(|line| format!("{pad}{line}"))
        .collect()
}
