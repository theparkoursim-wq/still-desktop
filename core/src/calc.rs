//! A calculator that shows the whole sum.

use crate::{
    app::{App, Ctx, Key, Touch},
    font::Face,
    paint::Canvas,
    rect::Rect,
};

const KEYS: [&str; 20] = ["C", "(", ")", "Del", "7", "8", "9", "÷", "4", "5", "6", "×", "1", "2", "3", "−", "0", ".", "=", "+"];

#[derive(Default)]
pub struct Calc {
    sum: String,
    answer: String,
    /// The answer is on show, so the next digit starts again.
    done: bool,
    held: Option<usize>,
}

/// Works out a sum with the usual order: brackets, then × and ÷, then + and −.
pub fn work_out(sum: &str) -> Result<f64, &'static str> {
    struct Reader<'a>(std::iter::Peekable<std::str::Chars<'a>>);
    impl Reader<'_> {
        fn sum(&mut self) -> Result<f64, &'static str> {
            let mut total = self.product()?;
            while let Some(op) = self.0.next_if(|c| matches!(c, '+' | '−')) {
                let n = self.product()?;
                total += if op == '+' { n } else { -n };
            }
            Ok(total)
        }
        fn product(&mut self) -> Result<f64, &'static str> {
            let mut total = self.value()?;
            loop {
                match self.0.peek() {
                    Some('÷') => {
                        self.0.next();
                        let by = self.value()?;
                        if by == 0.0 {
                            return Err("Can't divide by zero");
                        }
                        total /= by;
                    }
                    Some('×') => {
                        self.0.next();
                        total *= self.value()?;
                    }
                    Some('(') => total *= self.value()?,
                    _ => return Ok(total),
                }
            }
        }
        fn value(&mut self) -> Result<f64, &'static str> {
            if self.0.next_if_eq(&'−').is_some() {
                return Ok(-self.value()?);
            }
            if self.0.next_if_eq(&'(').is_some() {
                let n = self.sum()?;
                self.0.next_if_eq(&')');
                return Ok(n);
            }
            let mut digits = String::new();
            while let Some(c) = self.0.next_if(|c| c.is_ascii_digit() || *c == '.') {
                digits.push(c);
            }
            digits.parse().map_err(|_| "That sum isn't finished")
        }
    }
    let mut r = Reader(sum.chars().peekable());
    let n = r.sum()?;
    if r.0.next().is_some() { Err("That sum isn't finished") } else if n.is_finite() { Ok(n) } else { Err("Too big") }
}

/// Twelve digits, which hides the tiny errors of binary fractions.
pub fn show(n: f64) -> String {
    if n != 0.0 && !(1e-9..1e12).contains(&n.abs()) {
        return format!("{n:.8e}").replace('-', "−");
    }
    let places = (11 - n.abs().max(1.0).log10().floor() as i32).clamp(0, 12) as usize;
    let text = format!("{n:.places$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".into() } else { text.replace('-', "−") }
}

impl Calc {
    fn display(scale: f32, area: Rect) -> Rect {
        Rect::new(area.x, area.y, area.w, (86.0 * scale).round() as i32)
    }

    fn button(i: usize, scale: f32, area: Rect) -> Rect {
        let top = Self::display(scale, area).bottom();
        let (col, row) = (i as i32 % 4, i as i32 / 4);
        let (x, y) = (|n: i32| area.x + area.w * n / 4, |n: i32| top + (area.bottom() - top) * n / 5);
        Rect::new(x(col), y(row), x(col + 1) - x(col), y(row + 1) - y(row))
    }

    fn press(&mut self, ctx: &mut Ctx, key: &str) {
        ctx.dirty.add(Self::display(ctx.scale, ctx.area));
        let digit = key.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '(');
        if self.done && key != "=" {
            // Carry on from an answer, or start again after it.
            self.sum = if digit || self.answer.contains(char::is_alphabetic) { String::new() } else { std::mem::take(&mut self.answer) };
            self.answer.clear();
            self.done = false;
        }
        match key {
            "C" => self.sum.clear(),
            "Del" => drop(self.sum.pop()),
            "=" if self.sum.is_empty() => {}
            "=" => {
                self.answer = work_out(&self.sum).map_or_else(Into::into, show);
                self.done = true;
            }
            _ if self.sum.chars().count() < 40 => self.sum.push_str(key),
            _ => {}
        }
    }
}

impl App for Calc {
    fn name(&self) -> &'static str {
        "Calculator"
    }
    fn size(&self) -> (i32, i32) {
        (270, 380)
    }
    fn least(&self) -> (i32, i32) {
        (220, 300)
    }
    fn icon(&self) -> &'static [(f32, f32, f32, f32)] {
        &[(4.0, 7.0, 10.0, 7.0), (7.0, 4.0, 7.0, 10.0), (14.0, 7.0, 20.0, 7.0), (5.0, 15.0, 9.0, 19.0), (9.0, 15.0, 5.0, 19.0), (14.0, 15.5, 20.0, 15.5), (14.0, 19.0, 20.0, 19.0)]
    }

    fn paint(&self, c: &mut Canvas, area: Rect, _: bool) {
        let top = Self::display(c.scale, area);
        let right = |c: &mut Canvas, face, size: f32, y, text: &str, color| {
            // Long sums keep their end in sight.
            let mut text = text;
            let room = (area.w - c.u(28)) as f32;
            while !text.is_empty() && c.width_of(face, size, text) > room {
                let mut rest = text.chars();
                rest.next();
                text = rest.as_str();
            }
            c.text(face, size, (area.right() - c.u(14)) as f32 - c.width_of(face, size, text), y, text, color);
        };
        let (small, big) = if self.done { (self.sum.as_str(), self.answer.as_str()) } else { ("", if self.sum.is_empty() { "0" } else { &self.sum }) };
        let size = if big.contains(char::is_alphabetic) && !big.contains('e') || big.len() > 60 { 19.0 } else { 34.0 };
        let (y1, y2) = (top.y + c.u(26), top.y + c.u(66));
        right(c, Face::Regular, 15.0, y1, small, c.colors.ink);
        right(c, Face::Bold, if big.starts_with("Can't") || big.starts_with("That") { 19.0 } else { size }, y2, big, c.colors.ink);
        for (i, key) in KEYS.iter().enumerate() {
            let r = Self::button(i, c.scale, area);
            if r.meet(c.clip).is_empty() {
                continue;
            }
            let (ink, ground) = match (*key, self.held == Some(i)) {
                ("=", false) | (_, true) => (c.colors.paper, c.colors.ink),
                _ => (c.colors.ink, c.colors.paper),
            };
            c.fill(r, ground);
            c.fill(Rect::new(r.x, r.y, r.w, c.u(1)), c.colors.mark);
            if i % 4 > 0 {
                c.fill(Rect::new(r.x, r.y, c.u(1), r.h), c.colors.mark);
            }
            let plain = key.starts_with(|k: char| k.is_ascii_digit() || k == '.');
            c.label(if plain { Face::Regular } else { Face::Bold }, if *key == "Del" { 16.0 } else { 21.0 }, r, key, ink);
        }
    }

    fn touch(&mut self, ctx: &mut Ctx, touch: Touch, x: i32, y: i32) {
        let over = (0..KEYS.len()).find(|&i| Self::button(i, ctx.scale, ctx.area).has(x, y));
        match (touch, self.held) {
            (Touch::Down, old) => {
                if let Some(i) = old {
                    ctx.dirty.add(Self::button(i, ctx.scale, ctx.area));
                }
                self.held = over;
            }
            (Touch::Up, Some(i)) => {
                self.held = None;
                ctx.dirty.add(Self::button(i, ctx.scale, ctx.area));
                if over == Some(i) {
                    self.press(ctx, KEYS[i]);
                }
                return;
            }
            _ => return,
        }
        if let Some(i) = self.held {
            ctx.dirty.add(Self::button(i, ctx.scale, ctx.area));
        }
    }

    fn key(&mut self, ctx: &mut Ctx, key: Key) {
        match key {
            Key::Enter => self.press(ctx, "="),
            Key::Back => self.press(ctx, "Del"),
            Key::Escape | Key::Delete => self.press(ctx, "C"),
            Key::Copy => *ctx.copied = Some(if self.done { &self.answer } else { &self.sum }.replace('−', "-")),
            _ => {}
        }
    }

    fn text(&mut self, ctx: &mut Ctx, new: &str) {
        for c in new.chars() {
            let c = match c {
                '*' | 'x' => '×',
                '/' => '÷',
                '-' => '−',
                ',' => '.',
                c => c,
            };
            if let Some(key) = KEYS.iter().find(|k| k.chars().eq([c])).filter(|k| **k != "C") {
                self.press(ctx, key);
            }
        }
    }
}
