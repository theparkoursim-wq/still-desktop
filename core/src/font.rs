//! Reads the packed outlines made by `tools/font.py` and turns them into coverage masks.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// How much of each pixel a shape covers, from 0 to 255.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub cover: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Regular = 0,
    Bold = 1,
}

type P = (f32, f32);
struct Glyph {
    advance: f32,
    steps: Vec<(u8, P, P)>,
}

/// A letter as it lands on the screen: its size in bits, and the quarter of a pixel it starts at.
type Look = (Face, char, u32, u8);

pub struct Fonts {
    faces: [HashMap<char, Glyph>; 2],
    /// Drawn once for each character, size and quarter of a pixel, then reused.
    ready: RefCell<HashMap<Look, Rc<Mask>>>,
}

fn read(bytes: &[u8]) -> HashMap<char, Glyph> {
    let mut at = 0;
    let mut next = || {
        let (mut n, mut shift) = (0u32, 0);
        loop {
            let b = bytes[at];
            at += 1;
            n |= u32::from(b & 127) << shift;
            shift += 7;
            if b < 128 {
                return (n >> 1) as i32 ^ -((n & 1) as i32);
            }
        }
    };
    (0..next())
        .map(|_| {
            let c = char::from_u32(next() as u32).unwrap_or(' ');
            let advance = next() as f32 / 1000.0;
            let (mut x, mut y) = (0, 0);
            let steps = (0..next())
                .map(|_| {
                    let op = next() as u8;
                    let mut point = || {
                        x += next();
                        y += next();
                        (x as f32 / 1000.0, -y as f32 / 1000.0)
                    };
                    let a = point();
                    (op, a, if op == 2 { point() } else { a })
                })
                .collect();
            (c, Glyph { advance, steps })
        })
        .collect()
}

/// Exact area coverage: each edge adds what it covers of its pixels, and a running sum fills the inside.
struct Fill {
    w: usize,
    h: usize,
    sum: Vec<f32>,
}

impl Fill {
    fn edge(&mut self, a: P, b: P) {
        if a.1 == b.1 {
            return;
        }
        let (dir, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (b.0 - a.0) / (b.1 - a.1);
        let mut x = a.0;
        for row in a.1.max(0.0) as usize..self.h.min(b.1.ceil() as usize) {
            let (top, end) = ((row as f32).max(a.1), ((row + 1) as f32).min(b.1));
            let high = end - top;
            let next = x + slope * high;
            let d = dir * high;
            let (l, r) = if x < next { (x, next) } else { (next, x) };
            let (first, last) = (l.floor(), r.ceil());
            let line = row * (self.w + 2);
            let i = first as usize;
            if last as usize <= i + 1 {
                let mid = 0.5 * (l + r) - first;
                self.sum[line + i] += d * (1.0 - mid);
                self.sum[line + i + 1] += d * mid;
            } else {
                // The edge crosses several pixels in this row: share the area between them.
                let s = 1.0 / (r - l);
                let from = 1.0 - (l - first);
                let a0 = 0.5 * s * from * from;
                let to = r - last + 1.0;
                let am = 0.5 * s * to * to;
                self.sum[line + i] += d * a0;
                if last as usize == i + 2 {
                    self.sum[line + i + 1] += d * (1.0 - a0 - am);
                } else {
                    let a1 = s * (1.5 - (l - first));
                    self.sum[line + i + 1] += d * (a1 - a0);
                    for k in i + 2..last as usize - 1 {
                        self.sum[line + k] += d * s;
                    }
                    let a2 = a1 + (last - first - 3.0) * s;
                    self.sum[line + last as usize - 1] += d * (1.0 - a2 - am);
                }
                self.sum[line + last as usize] += d * am;
            }
            x = next;
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self { faces: [read(include_bytes!("../font/regular.bin")), read(include_bytes!("../font/semibold.bin"))], ready: RefCell::default() }
    }
}

impl Fonts {
    fn glyph(&self, face: Face, c: char) -> &Glyph {
        let face = &self.faces[face as usize];
        face.get(&c).unwrap_or_else(|| &face[&'?'])
    }

    pub fn has(&self, c: char) -> bool {
        self.faces[0].contains_key(&c)
    }

    pub fn advance(&self, face: Face, size: f32, c: char) -> f32 {
        self.glyph(face, c).advance * size
    }

    pub fn width(&self, face: Face, size: f32, text: &str) -> f32 {
        text.chars().map(|c| self.advance(face, size, c)).sum()
    }

    pub fn mask(&self, face: Face, size: f32, c: char, quarter: u8) -> Rc<Mask> {
        self.ready.borrow_mut().entry((face, c, size.to_bits(), quarter)).or_insert_with(|| Rc::new(self.draw(face, size, c, f32::from(quarter) / 4.0))).clone()
    }

    fn draw(&self, face: Face, size: f32, c: char, shift: f32) -> Mask {
        let steps = &self.glyph(face, c).steps;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in steps.iter().flat_map(|s| [s.1, s.2]) {
            (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
        }
        if steps.is_empty() {
            return Mask { x: 0, y: 0, w: 0, h: 0, cover: Vec::new() };
        }
        let (left, top) = ((x0 * size + shift).floor(), (y0 * size).floor());
        let (w, h) = (((x1 * size + shift).ceil() - left) as usize + 1, ((y1 * size).ceil() - top) as usize + 1);
        let mut fill = Fill { w, h, sum: vec![0.0; (w + 2) * h] };
        let at = |p: P| (p.0 * size + shift - left, p.1 * size - top);
        let (mut start, mut pen) = ((0.0, 0.0), (0.0, 0.0));
        for &(op, a, b) in steps {
            let (a, b) = (at(a), at(b));
            match op {
                0 => {
                    fill.edge(pen, start);
                    (start, pen) = (a, a);
                }
                1 => {
                    fill.edge(pen, a);
                    pen = a;
                }
                _ => {
                    const PARTS: usize = 6;
                    let from = pen;
                    for i in 1..=PARTS {
                        let t = i as f32 / PARTS as f32;
                        let u = 1.0 - t;
                        let mix = |p: f32, q: f32, r: f32| u * u * p + 2.0 * u * t * q + t * t * r;
                        let to = (mix(from.0, a.0, b.0), mix(from.1, a.1, b.1));
                        fill.edge(pen, to);
                        pen = to;
                    }
                }
            }
        }
        fill.edge(pen, start);
        let mut cover = Vec::with_capacity(w * h);
        for row in fill.sum.chunks(w + 2) {
            let mut total = 0.0;
            cover.extend(row[..w].iter().map(|v| {
                total += v;
                (total.abs().min(1.0) * 255.0 + 0.5) as u8
            }));
        }
        Mask { x: left as i32, y: top as i32, w: w as i32, h: h as i32, cover }
    }
}
