//! A picture made of cells. The host says how every cell should look, and only the cells that look
//! different from before are drawn.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    font::{Face, Fonts, Mask},
    paint::{Canvas, Colors, Order, middle, mix},
    rect::{Dirty, Rect},
};

/// A small image, such as an icon: `0xAARRGGBB`, with the colours already multiplied by their alpha.
#[derive(Debug, PartialEq)]
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u32>,
}

/// Draws text in letters that Still doesn't have: the text, its size in pixels and if it is bold.
pub type Other = fn(&str, f32, bool) -> Option<Mask>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Paper,
    Ground,
    Mark,
    Ink,
    /// Ink that steps back, and can still be read.
    Soft,
    Accent,
}

impl Colors {
    fn of(&self, t: Tone) -> u32 {
        match t {
            Tone::Paper => self.paper,
            Tone::Ground => self.ground,
            Tone::Mark => self.mark,
            Tone::Ink => self.ink,
            Tone::Soft => mix(self.paper, self.ink, 166),
            Tone::Accent => self.accent,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Put {
    Words {
        text: String,
        size: f32,
        bold: bool,
        tone: Tone,
        right: bool,
    },
    Picture(Rc<Picture>),
    /// Lines on a 24-point square.
    Strokes(&'static [(f32, f32, f32, f32)], Tone),
    Fill(Tone),
}

/// Something at a place inside a cell.
#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub at: Rect,
    pub put: Put,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cell<K> {
    pub key: K,
    pub rect: Rect,
    pub ground: Tone,
    pub parts: Vec<Part>,
}

/// A text, its size in bits, and if it is bold.
type Words = (String, u32, bool);

pub struct Board<K> {
    screen: Rect,
    scale: f32,
    colors: Colors,
    order: Order,
    pixels: Vec<u32>,
    fonts: Fonts,
    cells: Vec<Cell<K>>,
    dirty: Dirty,
    drawn: Vec<Rect>,
    other: Option<Other>,
    others: RefCell<HashMap<Words, Option<Rc<Mask>>>>,
}

impl<K: Copy + PartialEq> Board<K> {
    pub fn new(w: i32, h: i32, scale: f32, night: bool, order: Order, other: Option<Other>) -> Self {
        let mut b = Self {
            screen: Rect::default(),
            scale,
            colors: Colors::chart(night, order),
            order,
            pixels: Vec::new(),
            fonts: Fonts::default(),
            cells: Vec::new(),
            dirty: Dirty::default(),
            drawn: Vec::new(),
            other,
            others: RefCell::default(),
        };
        b.resize(w, h, scale, night);
        b
    }

    pub fn resize(&mut self, w: i32, h: i32, scale: f32, night: bool) {
        self.screen = Rect::new(0, 0, w.max(1), h.max(1));
        self.scale = scale;
        self.colors = Colors::chart(night, self.order);
        self.pixels = vec![0; (self.screen.w * self.screen.h) as usize];
        self.dirty = Dirty::default();
        self.dirty.add(self.screen);
        self.fonts = Fonts::default();
        self.others.borrow_mut().clear();
    }

    pub fn size(&self) -> (i32, i32) {
        (self.screen.w, self.screen.h)
    }
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
    pub fn u(&self, points: i32) -> i32 {
        (points as f32 * self.scale).round() as i32
    }

    /// How wide a text is, in pixels, also when its letters aren't Still's.
    pub fn width_of(&self, text: &str, size: f32, bold: bool) -> i32 {
        if text.chars().all(|c| self.fonts.has(c)) {
            self.fonts.width(if bold { Face::Bold } else { Face::Regular }, size * self.scale, text).ceil() as i32
        } else {
            self.other_words(text, size * self.scale, bold).map_or(0, |m| m.w)
        }
    }

    /// The cells must not overlap.
    pub fn show(&mut self, cells: Vec<Cell<K>>) {
        for c in self.cells.iter().filter(|c| !cells.contains(c)).chain(cells.iter().filter(|c| !self.cells.contains(c))) {
            self.dirty.add(c.rect);
        }
        self.cells = cells;
    }

    pub fn at(&self, x: i32, y: i32) -> Option<K> {
        self.cells.iter().find(|c| c.rect.has(x, y)).map(|c| c.key)
    }

    /// Everything has to be drawn again.
    pub fn all(&mut self) {
        self.dirty.add(self.screen);
    }

    /// Draws what changed and says where.
    pub fn frame(&mut self) -> &[Rect] {
        self.drawn = self.dirty.take(self.screen);
        let places = self.drawn.clone();
        self.draw(&places);
        &self.drawn
    }

    /// The picture that a full drawing would make, to check the small ones.
    pub fn whole(&mut self) -> Vec<u32> {
        let kept = self.pixels.clone();
        self.draw(&[self.screen]);
        std::mem::replace(&mut self.pixels, kept)
    }

    fn draw(&mut self, places: &[Rect]) {
        let mut pixels = std::mem::take(&mut self.pixels);
        for &place in places {
            let mut c = Canvas { pixels: &mut pixels, width: self.screen.w, clip: place, fonts: &self.fonts, colors: self.colors, scale: self.scale };
            c.fill(place, self.colors.paper);
            for cell in &self.cells {
                let inside = cell.rect.meet(place);
                if inside.is_empty() {
                    continue;
                }
                c.clip = inside;
                c.fill(cell.rect, self.colors.of(cell.ground));
                for part in &cell.parts {
                    c.clip = part.at.meet(inside);
                    if !c.clip.is_empty() {
                        self.put(&mut c, part);
                    }
                }
            }
        }
        self.pixels = pixels;
    }

    fn put(&self, c: &mut Canvas, part: &Part) {
        let at = part.at;
        match &part.put {
            Put::Fill(t) => c.fill(at, self.colors.of(*t)),
            Put::Strokes(lines, t) => c.strokes(at.x, at.y, at.w.min(at.h), 2.0, lines, self.colors.of(*t)),
            Put::Picture(p) => c.picture(p, at.x + (at.w - p.w) / 2, at.y + (at.h - p.h) / 2, self.order),
            Put::Words { text, size, bold, tone, right } => {
                let (color, base) = (self.colors.of(*tone), middle(at, size * self.scale));
                if text.chars().all(|ch| self.fonts.has(ch)) {
                    let face = if *bold { Face::Bold } else { Face::Regular };
                    let text = self.fit(face, *size, text, at.w as f32);
                    let x = if *right { at.right() as f32 - c.width_of(face, *size, &text) } else { at.x as f32 };
                    c.text(face, *size, x, base, &text, color);
                } else if let Some(m) = self.other_words(text, size * self.scale, *bold) {
                    // It has no dots at the end. The edge of the cell cuts it.
                    c.mask(&m, if *right { at.right() - m.w } else { at.x }, base, color);
                }
            }
        }
    }

    fn fit(&self, face: Face, size: f32, text: &str, room: f32) -> String {
        let size = size * self.scale;
        if self.fonts.width(face, size, text) <= room {
            return text.into();
        }
        let mut left = room - self.fonts.width(face, size, "…");
        let kept: String = text
            .chars()
            .take_while(|&c| {
                left -= self.fonts.advance(face, size, c);
                left >= 0.0
            })
            .collect();
        format!("{}…", kept.trim_end())
    }

    fn other_words(&self, text: &str, size: f32, bold: bool) -> Option<Rc<Mask>> {
        let mut kept = self.others.borrow_mut();
        // Titles come and go all day.
        if kept.len() > 300 {
            kept.clear();
        }
        kept.entry((text.into(), size.to_bits(), bold)).or_insert_with(|| self.other?(text, size, bold).map(Rc::new)).clone()
    }
}
