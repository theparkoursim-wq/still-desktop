//! Rectangles, and the list of those that must be drawn again.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }
    pub fn area(self) -> u64 {
        if self.is_empty() { 0 } else { self.w as u64 * self.h as u64 }
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    pub fn covers(self, o: Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
    pub fn meet(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, self.right().min(o.right()) - x, self.bottom().min(o.bottom()) - y)
    }
    pub fn inset(self, n: i32) -> Rect {
        Rect::new(self.x + n, self.y + n, self.w - 2 * n, self.h - 2 * n)
    }
    /// The parts of this rectangle that `o` does not cover: at most four, without overlaps.
    pub fn minus(self, o: Rect) -> impl Iterator<Item = Rect> {
        let m = self.meet(o);
        let parts = if m.is_empty() {
            [self, Rect::default(), Rect::default(), Rect::default()]
        } else {
            [
                Rect::new(self.x, self.y, self.w, m.y - self.y),
                Rect::new(self.x, m.bottom(), self.w, self.bottom() - m.bottom()),
                Rect::new(self.x, m.y, m.x - self.x, m.h),
                Rect::new(m.right(), m.y, self.right() - m.right(), m.h),
            ]
        };
        parts.into_iter().filter(|r| !r.is_empty())
    }
}

/// What changed since the last frame. The rectangles never overlap, so no pixel is drawn twice.
#[derive(Default)]
pub struct Dirty(Vec<Rect>);

impl Dirty {
    pub fn add(&mut self, r: Rect) {
        if r.is_empty() {
            return;
        }
        let mut new = vec![r];
        for &old in &self.0 {
            new = new.into_iter().flat_map(|n| n.minus(old)).collect();
        }
        self.0.append(&mut new);
    }
    pub fn take(&mut self, screen: Rect) -> Vec<Rect> {
        std::mem::take(&mut self.0).into_iter().map(|r| r.meet(screen)).filter(|r| !r.is_empty()).collect()
    }
}
