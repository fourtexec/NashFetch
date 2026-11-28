// Original panoramic pixel scenes on a shared 160 × 32 design grid.
use crate::art::Theme;
use image::{
    Rgb, RgbImage,
    imageops::{self, FilterType},
};
use std::fmt::Write;

type Color = [u8; 3];
type Point = (i32, i32);
struct Canvas(RgbImage);
impl Canvas {
    fn dot(&mut self, x: i32, y: i32, c: Color) {
        if let Some(p) = self.0.get_pixel_mut_checked(x as u32, y as u32) {
            *p = Rgb(c);
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for row in y..y + h {
            for col in x..x + w {
                self.dot(col, row, c);
            }
        }
    }
    fn disc(&mut self, x: i32, y: i32, r: i32, c: Color) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.dot(x + dx, y + dy, c);
                }
            }
        }
    }
    fn polygon(&mut self, points: &[Point], c: Color) {
        let mut crossings = Vec::new();
        for y in 0..32 {
            crossings.clear();
            for (&(x1, y1), &(x2, y2)) in points.iter().zip(points.iter().cycle().skip(1)) {
                let scan = y as f32 + 0.5;
                if (y1 as f32 > scan) != (y2 as f32 > scan) {
                    crossings
                        .push(x1 as f32 + (scan - y1 as f32) * (x2 - x1) as f32 / (y2 - y1) as f32);
                }
            }
            crossings.sort_unstable_by(f32::total_cmp);
            for pair in crossings.as_chunks::<2>().0 {
                for x in (pair[0] - 0.5).ceil() as i32..(pair[1] - 0.5).ceil() as i32 {
                    self.dot(x, y, c);
                }
            }
        }
    }
    fn water(&mut self, top: i32, base: Color, glint: Color) {
        self.rect(0, top, 160, 32 - top, base);
        for i in 0..53 {
            let y = top + 1 + (i * 11 + i / 3) % (32 - top - 1);
            self.rect((i * 43 + y * 3) % 160, y, 1 + i % 5, 1, glint);
        }
    }
}

fn night(c: &mut Canvas, sky: Color) {
    c.disc(120, 6, 5, [241, 219, 162]);
    c.disc(123, 4, 5, sky);
    for i in 0..23 {
        c.dot((i * 47 + 8) % 160, (i * 7 + i / 4) % 11, [132, 160, 184]);
    }
    for i in 0..29 {
        let x = i * 6;
        let h = 3 + (i * 7 + i / 3) % 12;
        let top = 23 - h;
        c.rect(x, top, 5, h, [46, 66, 91]);
        if i % 5 == 0 {
            c.rect(x + 2, top - 3, 1, 3, [91, 113, 140]);
        }
        for y in (top + 2..22).step_by(3) {
            if (i + y) % 3 != 0 {
                c.rect(x + 1, y, 2, 1, [221, 170, 108]);
            }
        }
    }
    c.water(23, [24, 44, 66], [45, 73, 93]);
    let steel = [79, 116, 128];
    for x in 4i32..154 {
        let span = (x - 32).rem_euclid(80) as f32 / 80.;
        let y = (8. + 48. * span * (1. - span)).round() as i32;
        c.dot(x, y, steel);
        if x % 5 == 2 {
            c.rect(x, y, 1, 22 - y, steel);
        }
    }
    for x in [32, 112] {
        c.rect(x - 1, 7, 3, 22, [47, 80, 94]);
        c.rect(x - 1, 7, 1, 15, [136, 171, 166]);
    }
    c.rect(0, 22, 160, 2, [42, 62, 79]);
    c.rect(0, 22, 160, 1, [123, 150, 138]);
}

fn coast(c: &mut Canvas) {
    c.disc(31, 6, 4, [241, 189, 105]);
    for (x, y) in [(8, 4), (68, 7), (102, 3)] {
        c.rect(x, y, 11, 1, [211, 221, 221]);
        c.rect(x + 3, y - 1, 5, 1, [211, 221, 221]);
    }
    c.water(19, [98, 168, 174], [163, 202, 195]);
    c.polygon(
        &[
            (0, 21),
            (12, 16),
            (20, 17),
            (29, 14),
            (48, 16),
            (53, 20),
            (65, 22),
            (51, 25),
            (35, 25),
            (21, 29),
            (0, 31),
        ],
        [82, 113, 93],
    );
    c.polygon(
        &[
            (0, 26),
            (22, 21),
            (41, 21),
            (53, 19),
            (65, 22),
            (51, 25),
            (35, 25),
            (21, 29),
            (0, 31),
        ],
        [121, 99, 86],
    );
    c.polygon(&[(30, 17), (32, 6), (35, 6), (37, 17)], [246, 232, 200]);
    c.rect(32, 10, 4, 3, [181, 84, 62]);
    c.rect(31, 5, 5, 2, [73, 95, 100]);
    c.dot(33, 5, [255, 218, 128]);
    c.polygon(&[(30, 5), (34, 2), (37, 5)], [164, 66, 57]);
    for (x, y) in [(92, 22), (124, 26)] {
        c.polygon(&[(x, y), (x + 5, y - 8), (x + 5, y)], [255, 244, 215]);
        c.polygon(&[(x + 6, y - 6), (x + 10, y), (x + 6, y)], [210, 130, 91]);
        c.polygon(
            &[
                (x - 1, y + 1),
                (x + 12, y + 1),
                (x + 9, y + 3),
                (x + 1, y + 3),
            ],
            [70, 90, 94],
        );
    }
}

fn desert(c: &mut Canvas) {
    c.disc(105, 11, 8, [244, 152, 104]);
    c.rect(95, 13, 21, 1, [176, 99, 107]);
    c.rect(95, 16, 20, 1, [176, 99, 107]);
    c.polygon(
        &[
            (0, 21),
            (13, 19),
            (21, 13),
            (40, 12),
            (43, 8),
            (58, 8),
            (63, 16),
            (81, 20),
            (101, 17),
            (118, 17),
            (123, 12),
            (139, 11),
            (143, 17),
            (160, 20),
            (160, 32),
            (0, 32),
        ],
        [154, 88, 103],
    );
    c.polygon(
        &[
            (0, 19),
            (18, 16),
            (24, 8),
            (27, 7),
            (28, 3),
            (42, 3),
            (43, 10),
            (50, 17),
            (65, 21),
            (87, 23),
            (113, 22),
            (138, 19),
            (160, 20),
            (160, 32),
            (0, 32),
        ],
        [189, 104, 83],
    );
    c.polygon(
        &[
            (37, 4),
            (42, 3),
            (43, 10),
            (50, 17),
            (66, 21),
            (48, 19),
            (36, 14),
        ],
        [133, 74, 80],
    );
    c.polygon(
        &[
            (0, 24),
            (30, 20),
            (56, 21),
            (85, 25),
            (116, 25),
            (143, 21),
            (160, 20),
            (160, 32),
            (0, 32),
        ],
        [114, 69, 80],
    );
    c.polygon(
        &[
            (0, 28),
            (29, 24),
            (56, 26),
            (85, 29),
            (116, 28),
            (142, 23),
            (160, 23),
            (160, 32),
            (0, 32),
        ],
        [76, 51, 69],
    );
    for (x, y, h) in [(16, 29, 11), (135, 25, 8), (143, 25, 5)] {
        let ink = [63, 47, 65];
        c.rect(x, y - h, 2, h, ink); // trunk
        c.rect(x - 3, y - h + 2, 1, 4, ink);
        c.rect(x - 3, y - h + 5, 4, 1, ink);
        c.rect(x + 2, y - h + 3, 3, 1, ink);
        c.rect(x + 4, y - h, 1, 4, ink);
    }
}

fn ice(c: &mut Canvas) {
    for x in 0..160 {
        let t = x as f32;
        let y = (5. + 3. * (t * 0.054).sin() + 2. * (t * 0.11).cos()) as i32;
        c.rect(x, y, 1, 3, [36, 94, 100]);
        c.dot(x, y + 2, [78, 155, 142]);
    }
    c.polygon(
        &[
            (0, 20),
            (22, 11),
            (39, 17),
            (63, 9),
            (81, 17),
            (105, 12),
            (119, 16),
            (143, 10),
            (160, 17),
            (160, 25),
            (0, 25),
        ],
        [64, 108, 130],
    );
    for (x, h, w) in [(9, 10, 23), (44, 17, 28), (91, 12, 22), (134, 16, 30)] {
        let peak = (x, 23 - h);
        c.polygon(&[(x - w, 23), peak, (x + w, 23)], [117, 172, 185]);
        c.polygon(
            &[peak, (x + w, 23), (x + 3, 21), (x + 6, 18)],
            [68, 123, 150],
        );
        c.polygon(
            &[
                (x - w / 2, 23 - h / 2),
                peak,
                (x + w / 2, 23 - h / 2),
                (x + 4, 23 - h / 2 - 2),
                (x, 23 - h / 2 + 1),
                (x - 2, 23 - h / 2 - 2),
            ],
            [218, 240, 230],
        );
    }
    c.water(23, [40, 87, 110], [75, 125, 142]);
    for (x, y, w) in [(11, 27, 25), (61, 24, 12), (89, 29, 32), (142, 26, 15)] {
        c.polygon(
            &[
                (x, y),
                (x + 4, y - 2),
                (x + w, y - 1),
                (x + w - 3, y + 1),
                (x + 5, y + 2),
            ],
            [172, 216, 215],
        );
        c.rect(x + 5, y + 1, w - 8, 1, [100, 167, 184]);
    }
}

pub fn panorama(theme: Theme, width: usize, rows: usize, color: bool) -> Vec<String> {
    let sky = match theme {
        Theme::Dark => [17, 22, 32],
        Theme::Light => [245, 246, 241],
        Theme::Dusk => [44, 28, 43],
        Theme::Glacier => [13, 39, 51],
    };
    let mut canvas = Canvas(RgbImage::from_pixel(160, 32, Rgb(sky)));
    match theme {
        Theme::Dark => night(&mut canvas, sky),
        Theme::Light => coast(&mut canvas),
        Theme::Dusk => desert(&mut canvas),
        Theme::Glacier => ice(&mut canvas),
    }
    let img = imageops::resize(
        &canvas.0,
        width as u32,
        (rows * 2) as u32,
        FilterType::Nearest,
    );
    if !color {
        return crate::art::lines(&img, false);
    }
    (0..img.height())
        .step_by(2)
        .map(|y| {
            let mut line = String::new();
            let mut previous = None;
            for x in 0..img.width() {
                let upper = img[(x, y)].0;
                let lower = img[(x, y + 1)].0;
                if upper == sky && lower == sky {
                    if previous.take().is_some() {
                        line.push_str("\x1b[0m");
                    }
                    line.push(' ');
                } else {
                    if previous != Some((upper, lower)) {
                        let [r, g, b] = upper;
                        let [u, v, w] = lower;
                        write!(line, "\x1b[38;2;{r};{g};{b};48;2;{u};{v};{w}m").unwrap();
                        previous = Some((upper, lower));
                    }
                    line.push('▀');
                }
            }
            line.push_str("\x1b[0m");
            line
        })
        .collect()
}
