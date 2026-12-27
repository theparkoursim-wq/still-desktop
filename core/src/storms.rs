//! Find the storms: nine by nine squares, ten of them with lightning.

use crate::{
    app::{App, Ctx, Touch},
    chart::Dice,
    font::Face,
    paint::Canvas,
    rect::Rect,
};

const SIDE: usize = 9;
const STORMS: usize = 10;
const BOLT: [(f32, f32, f32, f32); 3] = [(14.0, 4.0, 8.0, 13.0), (8.0, 13.0, 15.0, 12.0), (15.0, 12.0, 10.0, 20.0)];
const FLAG: [(f32, f32, f32, f32); 3] = [(8.0, 5.0, 8.0, 20.0), (8.0, 5.0, 17.0, 9.0), (17.0, 9.0, 8.0, 13.0)];

#[derive(Clone, Copy, Default, PartialEq)]
struct Square {
    storm: bool,
    open: bool,
    flag: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    New,
    Playing,
    Won,
    Lost,
}

pub struct Storms {
    squares: [Square; SIDE * SIDE],
    state: State,
    /// A tap puts a flag, for screens without a right button.
    flagging: bool,
    games: u64,
}

impl Default for Storms {
    fn default() -> Self {
        Self { squares: [Square::default(); SIDE * SIDE], state: State::New, flagging: false, games: 0 }
    }
}

fn around(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy))).filter(move |&(a, b)| (a, b) != (x, y) && (0..SIDE as i32).contains(&a) && (0..SIDE as i32).contains(&b)).map(|(a, b)| b as usize * SIDE + a as usize)
}

impl Storms {
    fn count(&self, i: usize) -> usize {
        around(i).filter(|&n| self.squares[n].storm).count()
    }

    fn parts(scale: f32, area: Rect) -> (Rect, Rect, Rect, Rect) {
        let u = |n: i32| (n as f32 * scale).round() as i32;
        let head = Rect::new(area.x, area.y, area.w, u(46));
        let button = |right: i32, w: i32| Rect::new(area.right() - u(right), area.y + u(8), u(w), u(30));
        let cell = ((area.w - u(20)).min(area.h - head.h - u(10)) / SIDE as i32).max(1);
        let all = cell * SIDE as i32;
        (head, button(132, 58), button(68, 58), Rect::new(area.x + (area.w - all) / 2, head.bottom(), all, all))
    }

    fn square(board: Rect, i: usize) -> Rect {
        let side = board.w / SIDE as i32;
        Rect::new(board.x + side * (i % SIDE) as i32, board.y + side * (i / SIDE) as i32, side, side)
    }

    fn open(&mut self, first: usize, seed: u64) {
        if self.state == State::New {
            // The first square and the ones around it are always calm.
            let mut dice = Dice(seed ^ self.games);
            let mut left = STORMS;
            while left > 0 {
                let i = dice.below(self.squares.len());
                if i != first && !self.squares[i].storm && around(first).all(|n| n != i) {
                    self.squares[i].storm = true;
                    left -= 1;
                }
            }
            self.state = State::Playing;
        }
        let mut next = vec![first];
        if self.squares[first].open {
            // Opening a number whose storms are all flagged opens the rest around it.
            if around(first).filter(|&n| self.squares[n].flag).count() == self.count(first) {
                next.extend(around(first));
            }
        }
        while let Some(i) = next.pop() {
            let s = &mut self.squares[i];
            if s.flag || s.open {
                continue;
            }
            s.open = true;
            if s.storm {
                self.state = State::Lost;
            } else if self.count(i) == 0 {
                next.extend(around(i));
            }
        }
        if self.state == State::Playing && self.squares.iter().all(|s| s.open != s.storm) {
            self.state = State::Won;
        }
    }
}

impl App for Storms {
    fn name(&self) -> &'static str {
        "Storms"
    }
    fn size(&self) -> (i32, i32) {
        (330, 394)
    }
    fn least(&self) -> (i32, i32) {
        (280, 344)
    }
    fn icon(&self) -> &'static [(f32, f32, f32, f32)] {
        &BOLT
    }

    fn paint(&self, c: &mut Canvas, area: Rect, _: bool) {
        let (head, flag, new, board) = Self::parts(c.scale, area);
        let left = STORMS as i32 - self.squares.iter().filter(|s| s.flag).count() as i32;
        let say = match self.state {
            State::Won => "All found".into(),
            State::Lost => "Struck".into(),
            _ => format!("{left} storms left").replace('-', "−"),
        };
        let clip = c.clip;
        c.clip = Rect::new(area.x, head.y, flag.x - area.x, head.h).meet(clip);
        if !c.clip.is_empty() {
            c.text(Face::Bold, 17.0, (area.x + c.u(12)) as f32, crate::paint::middle(head, 17.0 * c.scale), &say, c.colors.ink);
        }
        c.clip = clip;
        for (r, name, on) in [(flag, "Flag", self.flagging), (new, "New", false)] {
            let (ink, ground) = if on { (c.colors.paper, c.colors.ink) } else { (c.colors.ink, c.colors.paper) };
            c.fill(r, ground);
            c.frame(r, c.u(1), c.colors.ink);
            c.label(Face::Bold, 14.0, r, name, ink);
        }
        for (i, s) in self.squares.iter().enumerate() {
            let r = Self::square(board, i);
            if r.meet(c.clip).is_empty() {
                continue;
            }
            let inner = Rect::new(r.x, r.y, r.w - c.u(1), r.h - c.u(1));
            let show = s.open || self.state == State::Lost && s.storm && !s.flag;
            c.fill(inner, if show { c.colors.ground } else { c.colors.mark });
            let icon = r.w * 3 / 4;
            let (x, y) = (r.x + (r.w - icon) / 2, r.y + (r.h - icon) / 2);
            if show && s.storm {
                if s.open {
                    c.fill(inner, c.colors.accent);
                }
                c.strokes(x, y, icon, 2.4, &BOLT, if s.open { c.colors.paper } else { c.colors.accent });
            } else if show && self.count(i) > 0 {
                let n = self.count(i);
                let color = if n > 2 { c.colors.accent } else { c.colors.ink };
                c.label(Face::Bold, 18.0, inner, &n.to_string(), color);
            } else if s.flag {
                c.strokes(x, y, icon, 2.2, &FLAG, c.colors.ink);
            }
        }
    }

    fn touch(&mut self, ctx: &mut Ctx, touch: Touch, x: i32, y: i32) {
        if !matches!(touch, Touch::Down | Touch::Right) {
            return;
        }
        let (head, flag, new, board) = Self::parts(ctx.scale, ctx.area);
        let before = (self.squares, self.state);
        if new.has(x, y) {
            *self = Self { games: self.games + 1, flagging: self.flagging, ..Self::default() };
        } else if flag.has(x, y) {
            self.flagging = !self.flagging;
            ctx.dirty.add(flag);
        } else if let Some(i) = (0..SIDE * SIDE).find(|&i| Self::square(board, i).has(x, y))
            && matches!(self.state, State::New | State::Playing)
        {
            if (touch == Touch::Right || self.flagging) && !self.squares[i].open {
                self.squares[i].flag ^= true;
            } else if touch == Touch::Down {
                self.open(i, ctx.seed);
            }
        }
        if before != (self.squares, self.state) {
            ctx.dirty.add(Rect::new(head.x, head.y, flag.x - head.x, head.h));
            for i in 0..SIDE * SIDE {
                if before.0[i] != self.squares[i] || before.1 != self.state && self.squares[i].storm {
                    ctx.dirty.add(Self::square(board, i));
                }
            }
        }
    }
}
