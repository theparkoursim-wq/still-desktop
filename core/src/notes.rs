//! A plain text editor that draws only the lines that change.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use crate::{
    app::{App, Ctx, Key, Touch},
    font::{Face, Fonts},
    paint::Canvas,
    rect::Rect,
};

const SIZE: f32 = 16.0;
const LINE: i32 = 24;
const PAD: i32 = 14;
const MOST: usize = 100_000;

pub struct Notes {
    text: Vec<char>,
    /// The caret, and the other end of the selection.
    at: usize,
    from: usize,
    /// Where each line on the screen starts and ends in the text.
    rows: Vec<(usize, usize)>,
    top: usize,
    pub changed: bool,
}

const HELLO: &str = "Still\n\nThis desktop draws only the pixels that change. Type here and it draws one line. Stop, and it draws nothing.\n\nOpen Cost to see where the work goes. Then move a window and look again.\n\nThe caret doesn't blink. That would be a drawing every half second, for as long as you think.";

impl Default for Notes {
    fn default() -> Self {
        Self { text: HELLO.chars().collect(), at: 0, from: 0, rows: vec![(0, 0)], top: 0, changed: false }
    }
}

impl Notes {
    pub fn read(&self) -> String {
        self.text.iter().collect()
    }

    pub fn load(&mut self, text: &str) {
        *self = Self { text: text.chars().take(MOST).collect(), ..Self::default() };
    }

    fn visible(ctx_scale: f32, area: Rect) -> usize {
        ((area.h as f32 - 2.0 * PAD as f32 * ctx_scale) / (LINE as f32 * ctx_scale)).max(1.0) as usize
    }

    fn wrap(&mut self, fonts: &Fonts, scale: f32, area: Rect) {
        let room = area.w as f32 - 2.0 * PAD as f32 * scale - 4.0 * scale;
        self.rows.clear();
        let (mut start, mut space, mut width) = (0, None, 0.0);
        let mut i = 0;
        while i < self.text.len() {
            let c = self.text[i];
            if c == '\n' {
                self.rows.push((start, i));
                (start, space, width) = (i + 1, None, 0.0);
            } else {
                width += fonts.advance(Face::Regular, SIZE * scale, c);
                if width > room && i > start && c != ' ' {
                    let end = space.map_or(i, |s: usize| s + 1);
                    self.rows.push((start, end));
                    (start, space, width) = (end, None, 0.0);
                    i = end;
                    continue;
                }
                if c == ' ' {
                    space = Some(i);
                }
            }
            i += 1;
        }
        self.rows.push((start, self.text.len()));
    }

    fn row_of(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.0 <= at).unwrap_or(0)
    }

    fn picked(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }

    fn row_rect(&self, i: usize, scale: f32, area: Rect) -> Rect {
        let y = |n: usize| area.y + ((PAD + LINE * n as i32) as f32 * scale).round() as i32;
        Rect::new(area.x, y(i), area.w, y(i + 1) - y(i)).meet(area)
    }

    /// One number for each visible line. If it is the same after an edit, that line looks the same.
    fn looks(&self, scale: f32, area: Rect) -> Vec<u64> {
        let (a, b) = self.picked();
        (0..Self::visible(scale, area))
            .map(|i| {
                let mut h = DefaultHasher::new();
                if let Some(&(s, e)) = self.rows.get(self.top + i) {
                    self.text[s..e].hash(&mut h);
                    (a.clamp(s, e + 1) - s, b.clamp(s, e + 1) - s, a == b).hash(&mut h);
                    (self.row_of(self.at) == self.top + i).then_some(self.at).map(|p| p - s).hash(&mut h);
                }
                h.finish()
            })
            .collect()
    }

    fn change(&mut self, ctx: &mut Ctx, act: impl FnOnce(&mut Self)) {
        let before = (self.looks(ctx.scale, ctx.area), self.top, self.rows.len());
        let long = self.text.len();
        act(self);
        if self.changed || self.text.len() != long {
            self.wrap(ctx.fonts, ctx.scale, ctx.area);
        }
        let (row, fit) = (self.row_of(self.at), Self::visible(ctx.scale, ctx.area));
        self.top = self.top.clamp((row + 1).saturating_sub(fit), row);
        self.mark(ctx, before);
    }

    fn mark(&self, ctx: &mut Ctx, (old, top, rows): (Vec<u64>, usize, usize)) {
        for (i, (a, b)) in old.iter().zip(self.looks(ctx.scale, ctx.area)).enumerate() {
            if *a != b {
                ctx.dirty.add(self.row_rect(i, ctx.scale, ctx.area));
            }
        }
        if top != self.top || rows != self.rows.len() {
            ctx.dirty.add(Self::bar(ctx.scale, ctx.area));
        }
    }

    fn bar(scale: f32, area: Rect) -> Rect {
        let w = (5.0 * scale).round() as i32;
        Rect::new(area.right() - w, area.y, w, area.h)
    }

    fn put(&mut self, new: &str) {
        let (a, b) = self.picked();
        let room = MOST - (self.text.len() - (b - a)).min(MOST);
        let new: Vec<char> = new.chars().filter(|c| *c == '\n' || !c.is_control()).take(room).collect();
        self.at = a + new.len();
        self.from = self.at;
        self.text.splice(a..b, new);
        self.changed = true;
    }

    fn hit(&self, ctx: &Ctx, x: i32, y: i32) -> usize {
        let line = (y - ctx.area.y - ctx.u(PAD)).div_euclid(ctx.u(LINE).max(1));
        let row = (self.top as i32 + line).clamp(0, self.rows.len() as i32 - 1) as usize;
        let (s, e) = self.rows[row];
        let mut left = (ctx.area.x + ctx.u(PAD)) as f32;
        for (i, &ch) in self.text.iter().enumerate().take(e).skip(s) {
            let w = ctx.fonts.advance(Face::Regular, SIZE * ctx.scale, ch);
            if (x as f32) < left + w / 2.0 {
                return i;
            }
            left += w;
        }
        // The end of a wrapped line is the start of the next one, so stay before its last space.
        if self.rows.get(row + 1).is_some_and(|n| n.0 == e) { e.saturating_sub(1).max(s) } else { e }
    }
}

impl App for Notes {
    fn name(&self) -> &'static str {
        "Notes"
    }
    fn size(&self) -> (i32, i32) {
        (430, 380)
    }
    fn least(&self) -> (i32, i32) {
        (220, 140)
    }
    fn icon(&self) -> &'static [(f32, f32, f32, f32)] {
        &[(4.0, 6.0, 20.0, 6.0), (4.0, 12.0, 20.0, 12.0), (4.0, 18.0, 13.0, 18.0)]
    }
    fn is_text(&self) -> bool {
        true
    }

    fn paint(&self, c: &mut Canvas, area: Rect, focus: bool) {
        let (a, b) = self.picked();
        let left = (area.x + c.u(PAD)) as f32;
        let fit = Self::visible(c.scale, area);
        for (i, &(s, e)) in self.rows.iter().enumerate().skip(self.top).take(fit) {
            let r = self.row_rect(i - self.top, c.scale, area);
            if r.meet(c.clip).is_empty() {
                continue;
            }
            let (fonts, size) = (c.fonts, SIZE * c.scale);
            let x_of = |to: usize| left + self.text[s..to].iter().map(|&ch| fonts.advance(Face::Regular, size, ch)).sum::<f32>();
            if a < b && a <= e && b > s {
                let (x1, x2) = (x_of(a.max(s)) as i32, x_of(b.min(e)) as i32 + if b > e { c.u(5) } else { 0 });
                c.fill(Rect::new(x1, r.y, x2 - x1, r.h), c.colors.mark);
            }
            let caret = (focus && self.row_of(self.at) == i).then(|| x_of(self.at.min(e)) as i32);
            let line: String = self.text[s..e].iter().collect();
            c.text(Face::Regular, SIZE, left, r.y + c.u(17), &line, c.colors.ink);
            if let Some(x) = caret {
                c.fill(Rect::new(x, r.y + c.u(2), c.u(2), r.h - c.u(4)), c.colors.accent);
            }
        }
        if self.rows.len() > fit {
            let bar = Self::bar(c.scale, area);
            let (all, len) = (self.rows.len() as i64, i64::from(bar.h));
            let y = (len * self.top as i64 / all) as i32;
            c.fill(Rect::new(bar.x, bar.y + y, bar.w, (len * fit as i64 / all).max(1) as i32), c.colors.mark);
        }
    }

    fn resized(&mut self, ctx: &mut Ctx) {
        self.wrap(ctx.fonts, ctx.scale, ctx.area);
        self.top = self.top.min(self.rows.len().saturating_sub(Self::visible(ctx.scale, ctx.area)));
    }

    fn touch(&mut self, ctx: &mut Ctx, touch: Touch, x: i32, y: i32) {
        if matches!(touch, Touch::Down | Touch::Drag) {
            let (at, shift) = (self.hit(ctx, x, y), ctx.shift);
            self.change(ctx, |n| {
                n.at = at;
                if touch == Touch::Down && !shift {
                    n.from = at;
                }
            });
        }
    }

    fn wheel(&mut self, ctx: &mut Ctx, lines: i32) {
        let before = (self.looks(ctx.scale, ctx.area), self.top, self.rows.len());
        let most = self.rows.len().saturating_sub(Self::visible(ctx.scale, ctx.area));
        self.top = (self.top as i32 + lines).clamp(0, most as i32) as usize;
        self.mark(ctx, before);
    }

    fn text(&mut self, ctx: &mut Ctx, new: &str) {
        self.change(ctx, |n| n.put(new));
    }

    fn key(&mut self, ctx: &mut Ctx, key: Key) {
        let (a, b) = self.picked();
        if matches!(key, Key::Copy | Key::Cut) && a < b {
            *ctx.copied = Some(self.text[a..b].iter().collect());
        }
        let (shift, page) = (ctx.shift, Self::visible(ctx.scale, ctx.area) as i32);
        self.change(ctx, |n| {
            let row = n.row_of(n.at);
            let (s, e) = n.rows[row];
            let last = if n.rows.get(row + 1).is_some_and(|r| r.0 == e) { e.saturating_sub(1).max(s) } else { e };
            let jump = |by: i32| {
                let to = (row as i32 + by).clamp(0, n.rows.len() as i32 - 1) as usize;
                let (ts, te) = n.rows[to];
                if to == row { if by < 0 { 0 } else { n.text.len() } } else { (ts + n.at - s).min(if to + 1 < n.rows.len() { te.max(ts + 1) - usize::from(n.rows[to + 1].0 == te) } else { te }).max(ts) }
            };
            let to = match key {
                Key::Left if a < b && !shift => a,
                Key::Right if a < b && !shift => b,
                Key::Left => n.at.saturating_sub(1),
                Key::Right => (n.at + 1).min(n.text.len()),
                Key::Up => jump(-1),
                Key::Down => jump(1),
                Key::PageUp => jump(-page),
                Key::PageDown => jump(page),
                Key::Home => s,
                Key::End => last,
                Key::Enter => return n.put("\n"),
                Key::Cut if a < b => return n.put(""),
                Key::Back | Key::Delete => {
                    if a == b {
                        n.from = if key == Key::Back { a.saturating_sub(1) } else { (a + 1).min(n.text.len()) };
                    }
                    {
                        if n.from != n.at {
                            n.put("");
                        }
                        return;
                    }
                }
                Key::All => {
                    n.from = 0;
                    n.at = n.text.len();
                    return;
                }
                _ => return,
            };
            n.at = to.min(n.text.len());
            if !shift {
                n.from = n.at;
            }
        });
    }
}
