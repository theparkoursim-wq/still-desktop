//! Shows what the desktop has drawn, as a weather map of the work.

use crate::{
    app::{App, Ctx},
    chart::line,
    font::Face,
    paint::Canvas,
    rect::Rect,
};

pub const ACROSS: usize = 48;
pub const DOWN: usize = 27;

/// Counted by the desktop after every frame. What this window draws about itself is left out.
#[derive(Clone)]
pub struct Work {
    pub frames: u64,
    pub last: u64,
    pub total: u64,
    pub screen: Rect,
    /// Pixels drawn in each part of the screen.
    pub cells: Vec<u64>,
}

impl Default for Work {
    fn default() -> Self {
        Self { frames: 0, last: 0, total: 0, screen: Rect::new(0, 0, 16, 9), cells: vec![0; ACROSS * DOWN] }
    }
}

impl Work {
    pub fn add(&mut self, rects: &[Rect]) {
        self.frames += 1;
        self.last = rects.iter().map(|r| r.area()).sum();
        self.total += self.last;
        for r in rects {
            for (i, n) in self.cells.iter_mut().enumerate() {
                *n += Self::cell(self.screen, i).meet(*r).area();
            }
        }
    }

    fn cell(all: Rect, i: usize) -> Rect {
        let x = |n: usize| all.x + all.w * n as i32 / ACROSS as i32;
        let y = |n: usize| all.y + all.h * n as i32 / DOWN as i32;
        let (cx, cy) = (i % ACROSS, i / ACROSS);
        Rect::new(x(cx), y(cy), x(cx + 1) - x(cx), y(cy + 1) - y(cy))
    }
}

#[derive(Default)]
pub struct Cost {
    seen: Work,
    /// The height of the map at each of its pixels, with one more row and column.
    map: Vec<f32>,
    peak: (f32, f32),
}

/// 1234567 as 1,234,567.
pub fn commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Cost {
    fn place(&self, scale: f32, area: Rect) -> Rect {
        let u = |n: i32| (n as f32 * scale).round() as i32;
        let (top, pad) = (u(112), u(14));
        let room = Rect::new(area.x + pad, area.y + top, area.w - 2 * pad, area.h - top - pad);
        let s = self.seen.screen;
        let w = room.w.min(room.h * s.w / s.h.max(1)).max(1);
        Rect::new(room.x, room.y, w, (w * s.h / s.w.max(1)).clamp(1, room.h.max(1)))
    }

    pub fn update(&mut self, ctx: &mut Ctx, work: &Work) {
        self.seen = work.clone();
        self.draw_map(ctx);
        ctx.dirty.add(ctx.area);
    }

    fn draw_map(&mut self, ctx: &Ctx) {
        let r = self.place(ctx.scale, ctx.area);
        // How many times each part was drawn, on a scale where each line is half as much again.
        let times: Vec<f32> = (0..ACROSS * DOWN)
            .map(|i| {
                let area = Work::cell(self.seen.screen, i).area().max(1);
                (1.0 + self.seen.cells[i] as f32 / area as f32).log2() * 1.7 + 0.4
            })
            .collect();
        // A smooth curve through the parts: four neighbours each way, with these weights.
        let weights = |n: i32, cells: usize| -> Vec<([usize; 4], [f32; 4])> {
            (0..=n)
                .map(|i| {
                    let at = (i as f32 + 0.5) / n as f32 * cells as f32 - 0.5;
                    let (k, t) = (at.floor(), at - at.floor());
                    let near = [-1.0, 0.0, 1.0, 2.0].map(|d| (k + d).clamp(0.0, cells as f32 - 1.0) as usize);
                    let u = 1.0 - t;
                    (near, [u * u * u, 3.0 * t * t * t - 6.0 * t * t + 4.0, -3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0, t * t * t].map(|w| w / 6.0))
                })
                .collect()
        };
        let (across, down) = (weights(r.w, ACROSS), weights(r.h, DOWN));
        self.map.clear();
        let mut peak = (f32::MIN, 0);
        for (rows, wy) in &down {
            let mixed: Vec<f32> = (0..ACROSS).map(|x| (0..4).map(|k| times[rows[k] * ACROSS + x] * wy[k]).sum()).collect();
            for (cols, wx) in &across {
                let v = (0..4).map(|k| mixed[cols[k]] * wx[k]).sum();
                if v > peak.0 {
                    peak = (v, self.map.len());
                }
                self.map.push(v);
            }
        }
        let wide = r.w as usize + 1;
        self.peak = ((peak.1 % wide) as f32 / wide as f32, (peak.1 / wide) as f32 / (r.h + 1) as f32);
    }
}

impl App for Cost {
    fn name(&self) -> &'static str {
        "Cost"
    }
    fn size(&self) -> (i32, i32) {
        (460, 390)
    }
    fn least(&self) -> (i32, i32) {
        (330, 260)
    }
    fn icon(&self) -> &'static [(f32, f32, f32, f32)] {
        &[(3.0, 15.0, 8.0, 9.0), (8.0, 9.0, 14.0, 13.0), (14.0, 13.0, 21.0, 5.0), (3.0, 20.0, 9.0, 16.0), (9.0, 16.0, 14.0, 19.0), (14.0, 19.0, 21.0, 12.0)]
    }

    fn resized(&mut self, ctx: &mut Ctx) {
        self.draw_map(ctx);
    }

    fn paint(&self, c: &mut Canvas, area: Rect, _: bool) {
        let s = &self.seen;
        let x = (area.x + c.u(14)) as f32;
        let ink = c.colors.ink;
        let end = c.text(Face::Bold, 34.0, x, area.y + c.u(40), &commas(s.last), ink);
        c.text(Face::Regular, 16.0, end + c.scale * 8.0, area.y + c.u(40), "pixels in the last drawing", ink);
        let one = s.screen.area().max(1) as f64;
        let share = 100.0 * s.last as f64 / one;
        let share = if share > 0.0 && share < 0.1 { "under 0.1".into() } else { format!("{share:.1}") };
        c.text(Face::Regular, 15.0, x, area.y + c.u(66), &format!("{share}% of the screen. {} drawings, {:.1} screens in all.", commas(s.frames), s.total as f64 / one), ink);
        c.text(Face::Bold, 14.0, x, area.y + c.u(100), "Where it draws the most", ink);
        let r = self.place(c.scale, area);
        c.fill(r, c.colors.ground);
        let wide = r.w as usize + 1;
        if self.map.len() == wide * (r.h as usize + 1) {
            let thick = 1.1 * c.scale;
            c.shade(r, ink, |px, py| {
                let i = (py - r.y) as usize * wide + (px - r.x) as usize;
                line(self.map[i], self.map[i + 1], self.map[i + wide], thick) * 0.75
            });
            let (px, py) = (r.x + (self.peak.0 * r.w as f32) as i32, r.y + (self.peak.1 * r.h as f32) as i32);
            let side = c.u(26);
            c.label(Face::Bold, 24.0, Rect::new((px - side / 2).min(r.right() - side).max(r.x), (py - side / 2).min(r.bottom() - side).max(r.y), side, side), "H", c.colors.accent);
        }
        c.frame(r, c.u(1), ink);
    }
}
