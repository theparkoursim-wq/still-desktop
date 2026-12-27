//! Pressure maps: the wallpaper, and the lines in the Cost app.

use crate::{
    font::Face,
    paint::Canvas,
    rect::Rect,
};

/// A small generator with a fixed sequence, so one day always has the same weather.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z >> 31
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() % n as u64) as usize
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.roll() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// How much of a pixel lies on a line where the height is a whole number. `right` and `down` are the
/// heights one pixel away, which tell how far apart the lines are here.
pub fn line(height: f32, right: f32, down: f32, thick: f32) -> f32 {
    let (dx, dy) = (right - height, down - height);
    let steep = (dx * dx + dy * dy).sqrt().max(1e-5);
    thick / 2.0 + 0.5 - (height - height.round()).abs() / steep
}

struct Centre {
    x: f32,
    y: f32,
    power: f32,
    wide: f32,
    tall: f32,
}

/// The weather of one day, drawn once for the size of the screen.
pub struct Chart {
    w: i32,
    cover: Vec<u8>,
    /// Text on the map, with its middle: `(x, y, text, is_a_centre)`.
    notes: Vec<(i32, i32, String, bool)>,
}

impl Chart {
    pub fn new(w: i32, h: i32, scale: f32, day: i64) -> Self {
        let mut dice = Dice(day as u64);
        let (fw, fh) = (w as f32, h as f32);
        let unit = fh.max(fw * 0.5);
        // One centre in each cell of a 3 by 2 grid, high and low in turns.
        let turn = dice.below(2);
        let centres: Vec<Centre> = (0..6)
            .map(|i| {
                let high = (i + i / 3 + turn).is_multiple_of(2);
                Centre {
                    x: fw * ((i % 3) as f32 + dice.between(0.2, 0.8)) / 3.0,
                    y: fh * ((i / 3) as f32 + dice.between(0.2, 0.8)) / 2.0,
                    power: if high { dice.between(3.0, 5.5) } else { -dice.between(4.0, 7.5) },
                    wide: unit * dice.between(0.22, 0.42),
                    tall: unit * dice.between(0.18, 0.32),
                }
            })
            .collect();
        // Each centre is a bell across times a bell down, so a whole screen needs few exponentials.
        let bell = |n: i32, at: f32, size: f32| (0..=n).map(|i| (-((i as f32 - at) / size).powi(2)).exp()).collect::<Vec<_>>();
        let bells: Vec<_> = centres.iter().map(|c| (c.power, bell(w, c.x, c.wide), bell(h, c.y, c.tall))).collect();
        let height = |x: usize, y: usize| bells.iter().map(|(p, across, down)| p * across[x] * down[y]).sum::<f32>() + 0.3;
        let row = |y: usize| (0..=w as usize).map(|x| height(x, y)).collect::<Vec<_>>();
        let mut cover = Vec::with_capacity((w * h) as usize);
        let mut here = row(0);
        for y in 0..h as usize {
            let next = row(y + 1);
            cover.extend((0..w as usize).map(|x| (line(here[x], here[x + 1], next[x], 1.1 * scale).clamp(0.0, 1.0) * 255.0) as u8));
            here = next;
        }

        let mut notes: Vec<(i32, i32, String, bool)> = Vec::new();
        let apart = |notes: &Vec<(i32, i32, String, bool)>, x: i32, y: i32| notes.iter().all(|n| (n.0 - x).abs().max((n.1 - y).abs()) as f32 > 44.0 * scale);
        for c in &centres {
            notes.push((c.x as i32, c.y as i32, if c.power > 0.0 { "H" } else { "L" }.into(), true));
        }
        for c in &centres {
            // Walk away from the centre and write the pressure on the lines that are crossed.
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (mut x, mut y) = (c.x as i32, c.y as i32);
                let mut last = height(x as usize, y as usize);
                while x > 30 && y > 30 && x < w - 30 && y < h - 30 {
                    let v = height(x as usize, y as usize);
                    if last.floor() != v.floor() && apart(&notes, x, y) {
                        notes.push((x, y, format!("{}", 1012 + 4 * last.max(v).floor() as i32), false));
                    }
                    last = v;
                    (x, y) = (x + dx, y + dy);
                }
            }
        }
        Self { w, cover, notes }
    }

    pub fn paint(&self, c: &mut Canvas) {
        let r = c.clip;
        c.fill(r, c.colors.ground);
        let ink = c.colors.ink;
        let soft = crate::paint::mix(c.colors.ground, ink, 118);
        for y in r.y..r.bottom() {
            let at = (y * self.w + r.x) as usize;
            for (p, &a) in c.pixels[at..at + r.w as usize].iter_mut().zip(&self.cover[at..]) {
                if a > 0 {
                    *p = crate::paint::mix(*p, soft, u32::from(a) + u32::from(a >> 7));
                }
            }
        }
        for (x, y, text, centre) in &self.notes {
            let (face, size, color) = if *centre { (Face::Bold, 40.0, c.colors.accent) } else { (Face::Regular, 12.0, ink) };
            let (w, h) = (c.width_of(face, size, text) as i32 + c.u(6), c.u(size as i32 + 2));
            let place = Rect::new(x - w / 2, y - h / 2, w, h);
            if !place.meet(c.clip).is_empty() {
                c.fill(place, c.colors.ground);
                c.label(face, size, place, text, color);
            }
        }
    }
}
