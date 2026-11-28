use std::sync::atomic::{AtomicBool, Ordering};

#[derive(
    Default, Clone, Copy, PartialEq, Eq, clap::ValueEnum, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    En,
    Ru,
}
static ENGLISH: AtomicBool = AtomicBool::new(true);

impl Language {
    pub fn activate(self) {
        let en = match self {
            Self::En => true,
            Self::Ru => false,
            Self::Auto => ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .find_map(|key| std::env::var(key).ok().filter(|s| !s.is_empty()))
                .is_none_or(|locale| locale.split(['_', '.', '@', '-']).next() != Some("ru")),
        };
        ENGLISH.store(en, Ordering::Relaxed);
    }
}
pub fn tr<'a>(ru: &'a str, en: &'a str) -> &'a str {
    if ENGLISH.load(Ordering::Relaxed) {
        en
    } else {
        ru
    }
}
