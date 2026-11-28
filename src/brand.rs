use crate::{fit, logos};
use std::{fmt::Write, sync::LazyLock};

// The N is the color mark from the shell's own "nash --logo" output.
static MARK: LazyLock<image::DynamicImage> = LazyLock::new(|| {
    image::load_from_memory(include_bytes!("../assets/nash-mark.png")).expect("embedded Nash mark")
});

// Seven pixel rows per letter, in reading order: NashFetch.
const LETTERS: [[u8; 7]; 9] = [
    [9, 13, 13, 11, 11, 9, 9],
    [0, 0, 6, 1, 7, 9, 7],
    [0, 0, 7, 8, 6, 1, 14],
    [8, 8, 14, 9, 9, 9, 9],
    [15, 8, 8, 14, 8, 8, 8],
    [0, 0, 6, 9, 15, 8, 7],
    [4, 4, 15, 4, 4, 4, 3],
    [0, 0, 7, 8, 8, 8, 7],
    [8, 8, 14, 9, 9, 9, 9],
];
const WORD_WIDTH: usize = LETTERS.len() * 5 - 1;

fn lettering(color: bool) -> Vec<String> {
    (0..7)
        .step_by(2)
        .map(|row| {
            let mut line = String::new();
            for (i, letter) in LETTERS.iter().enumerate() {
                if i > 0 {
                    line.push(' ');
                }
                if color {
                    let [r, g, b] = if i < 4 {
                        [226, 241, 250]
                    } else {
                        [64, 218, 207]
                    };
                    write!(line, "\x1b[38;2;{r};{g};{b}m").unwrap();
                }
                for bit in (0..4).rev() {
                    let top = letter[row] >> bit & 1;
                    let bottom = letter.get(row + 1).copied().unwrap_or(0) >> bit & 1;
                    line.push([' ', '▀', '▄', '█'][(top + bottom * 2) as usize]);
                }
            }
            if color {
                line.push_str("\x1b[0m");
            }
            line
        })
        .collect()
}

pub fn banner(width: usize, height: usize, color: bool) -> Vec<(String, usize)> {
    let big = width >= WORD_WIDTH + 12 && height >= 5;
    let word_width = if big { WORD_WIDTH } else { 9 };
    let room = width.saturating_sub(word_width + 2);
    if room < 6 || height < 3 {
        let label = fit("NashFetch", width);
        let w = width.min(9);
        return vec![(label, w)];
    }
    let side = room.min(height.saturating_mul(2)).min(18) as u32;
    let (mark_width, mark) = logos::render(&MARK, side, side, color);
    let word = if big {
        lettering(color)
    } else if color {
        vec!["\x1b[1;38;2;226;241;250mNash\x1b[38;2;64;218;207mFetch\x1b[0m".into()]
    } else {
        vec!["NashFetch".into()]
    };
    let offset = mark.len().saturating_sub(word.len()) / 2;
    mark.into_iter()
        .enumerate()
        .map(|(i, mut line)| {
            let mut cells = mark_width;
            if let Some(label) = i.checked_sub(offset).and_then(|n| word.get(n)) {
                line.push_str("  ");
                line.push_str(label);
                cells += 2 + word_width;
            }
            (line, cells)
        })
        .collect()
}

pub fn centered(width: usize, height: usize, color: bool) -> Vec<String> {
    let rows = banner(width, height, color);
    let span = rows.iter().map(|(_, w)| *w).max().unwrap_or(0);
    let pad = " ".repeat(width.saturating_sub(span) / 2);
    rows.into_iter()
        .map(|(line, _)| format!("{pad}{line}"))
        .collect()
}
