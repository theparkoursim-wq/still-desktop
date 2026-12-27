//! Drawing into a slice of pixels, always inside one clip rectangle.
//!
//! Everything here gives a pixel the same colour whatever the clip is. That is what lets the desktop
//! draw a small piece again and get exactly what a full redraw would give.

use crate::{
    board::Picture,
    font::{Face, Fonts, Mask},
    rect::Rect,
};

/// Colours as the screen wants them. They are put in order once, here, and never converted again.
#[derive(Clone, Copy)]
pub struct Colors {
    pub ground: u32,
    pub paper: u32,
    pub ink: u32,
    pub accent: u32,
    pub mark: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// `0x00RRGGBB`, for native windows.
    Rgb,
    /// Bytes R, G, B, A in memory, for a canvas in a web page.
    Rgba,
}

impl Order {
    fn of(self, rgb: u32) -> u32 {
        match self {
            Order::Rgb => rgb,
            Order::Rgba => 0xFF00_0000 | (rgb & 0xFF) << 16 | rgb & 0xFF00 | rgb >> 16,
        }
    }
}

impl Colors {
    pub fn chart(night: bool, order: Order) -> Self {
        let c = |rgb: u32| order.of(rgb);
        if night {
            Self { ground: c(0x0E1B2E), paper: c(0x16263D), ink: c(0xDCE8F5), accent: c(0xFF6F91), mark: c(0x35507A) }
        } else {
            Self { ground: c(0xDCE8F5), paper: c(0xF8FBFE), ink: c(0x10233F), accent: c(0xB00040), mark: c(0xB9D3EE) }
        }
    }
}

/// `a` from 0 (only `under`) to 256 (only `over`), on all four bytes at once.
#[inline]
pub fn mix(under: u32, over: u32, a: u32) -> u32 {
    const M: u32 = 0x00FF_00FF;
    let even = (under & M) * (256 - a) + (over & M) * a;
    let odd = (under >> 8 & M) * (256 - a) + (over >> 8 & M) * a;
    even >> 8 & M | odd & !M
}

pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: i32,
    pub clip: Rect,
    pub fonts: &'a Fonts,
    pub colors: Colors,
    pub scale: f32,
}

impl Canvas<'_> {
    /// A length in points, as whole pixels.
    pub fn u(&self, points: i32) -> i32 {
        (points as f32 * self.scale).round() as i32
    }

    fn row(&mut self, x: i32, y: i32, w: i32) -> &mut [u32] {
        let at = (y * self.width + x) as usize;
        &mut self.pixels[at..at + w as usize]
    }

    pub fn fill(&mut self, r: Rect, color: u32) {
        let r = r.meet(self.clip);
        if !r.is_empty() {
            for y in r.y..r.bottom() {
                self.row(r.x, y, r.w).fill(color);
            }
        }
    }

    pub fn frame(&mut self, r: Rect, thick: i32, color: u32) {
        for part in r.minus(r.inset(thick)) {
            self.fill(part, color);
        }
    }

    /// Asks for the coverage of every pixel of `r` that is inside the clip.
    pub fn shade(&mut self, r: Rect, color: u32, cover: impl Fn(i32, i32) -> f32) {
        let r = r.meet(self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y..r.bottom() {
            for (i, p) in self.row(r.x, y, r.w).iter_mut().enumerate() {
                let a = (cover(r.x + i as i32, y).clamp(0.0, 1.0) * 256.0) as u32;
                if a > 0 {
                    *p = mix(*p, color, a);
                }
            }
        }
    }

    pub fn mask(&mut self, m: &Mask, x: i32, y: i32, color: u32) {
        let all = Rect::new(x + m.x, y + m.y, m.w, m.h);
        let r = all.meet(self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y..r.bottom() {
            let from = ((y - all.y) * m.w + r.x - all.x) as usize;
            for (p, &c) in self.row(r.x, y, r.w).iter_mut().zip(&m.cover[from..]) {
                if c > 0 {
                    *p = mix(*p, color, u32::from(c) + u32::from(c >> 7));
                }
            }
        }
    }

    pub fn picture(&mut self, p: &Picture, x: i32, y: i32, order: Order) {
        let all = Rect::new(x, y, p.w, p.h);
        let r = all.meet(self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y..r.bottom() {
            let from = ((y - all.y) * p.w + r.x - all.x) as usize;
            for (under, &over) in self.row(r.x, y, r.w).iter_mut().zip(&p.pixels[from..]) {
                let a = over >> 24;
                let over = order.of(over & 0x00FF_FFFF);
                // Already multiplied, so it is only added. The sum can't pass 255.
                *under = mix(*under, 0, a + (a >> 7)).wrapping_add(over) & if order == Order::Rgb { 0x00FF_FFFF } else { u32::MAX };
            }
        }
    }

    /// Draws text with its baseline at `y` and returns where it ends. `size` is in points.
    pub fn text(&mut self, face: Face, size: f32, x: f32, y: i32, text: &str, color: u32) -> f32 {
        let (fonts, size) = (self.fonts, size * self.scale);
        let mut x = x;
        for c in text.chars() {
            let at = (x * 4.0).round() as i32;
            let (whole, quarter) = (at.div_euclid(4), at.rem_euclid(4));
            // Some letters reach back to the left of where they start.
            if whole - (size as i32) < self.clip.right() {
                self.mask(&fonts.mask(face, size, c, quarter as u8), whole, y, color);
            }
            x += fonts.advance(face, size, c);
        }
        x
    }

    pub fn width_of(&self, face: Face, size: f32, text: &str) -> f32 {
        self.fonts.width(face, size * self.scale, text)
    }

    /// Text in the middle of a rectangle, which it never leaves.
    pub fn label(&mut self, face: Face, size: f32, r: Rect, text: &str, color: u32) {
        let x = r.x as f32 + (r.w as f32 - self.width_of(face, size, text)) / 2.0;
        let clip = self.clip;
        self.clip = r.meet(clip);
        if !self.clip.is_empty() {
            self.text(face, size, x, middle(r, size * self.scale), text, color);
        }
        self.clip = clip;
    }

    /// Lines drawn on a 24-point square: `(x1, y1, x2, y2)`, with a dot where both ends meet.
    pub fn strokes(&mut self, x: i32, y: i32, side: i32, thick: f32, lines: &[(f32, f32, f32, f32)], color: u32) {
        let k = side as f32 / 24.0;
        let half = thick * self.scale / 2.0;
        self.shade(Rect::new(x, y, side, side), color, |px, py| {
            let (px, py) = ((px - x) as f32 + 0.5, (py - y) as f32 + 0.5);
            let mut near = f32::MAX;
            for &(x1, y1, x2, y2) in lines {
                let (ax, ay, dx, dy) = (x1 * k, y1 * k, (x2 - x1) * k, (y2 - y1) * k);
                let long = dx * dx + dy * dy;
                let t = if long > 0.0 { (((px - ax) * dx + (py - ay) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                let (ex, ey) = (px - ax - t * dx, py - ay - t * dy);
                near = near.min(ex * ex + ey * ey);
            }
            half + 0.5 - near.sqrt()
        });
    }

    /// A circle on the same square, filled or as a line.
    pub fn ring(&mut self, r: Rect, cx: f32, cy: f32, radius: f32, thick: Option<f32>, color: u32) {
        self.shade(r, color, |px, py| {
            let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
            let d = (dx * dx + dy * dy).sqrt() - radius;
            thick.map_or(0.5 - d, |t| t / 2.0 + 0.5 - d.abs())
        });
    }
}

/// The baseline that puts text of this size, in pixels, in the middle of a rectangle.
pub fn middle(r: Rect, size: f32) -> i32 {
    (r.y as f32 + r.h as f32 / 2.0 + size * 0.35).round() as i32
}
