//! Windows, the bar, the menu, and deciding what to draw again.

use crate::{
    app::{App, Ctx, Key, Touch},
    calc::Calc,
    chart::Chart,
    cost::{Cost, Work},
    font::{Face, Fonts},
    notes::Notes,
    paint::{Canvas, Colors, Order, middle},
    rect::{Dirty, Rect},
    storms::Storms,
};

const TITLE: i32 = 32;
const BAR: i32 = 42;
const APPS: usize = 4;
/// The Cost window looks at the work at most this often, in milliseconds.
const LOOK: f64 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Text,
    Across,
    Down,
    Falling,
    Rising,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Move,
    Down,
    Up,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Free,
    Full,
    Left,
    Right,
}

struct Win {
    rect: Rect,
    /// Where it goes back to after filling the screen or half of it.
    free: Rect,
    fit: Fit,
    open: bool,
    hidden: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Hide,
    Full,
    Close,
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Nothing,
    Icon(usize),
    Start,
    Night,
    Task(usize),
    Menu(usize),
    Title(usize),
    Button(usize, Button),
    Edge(usize, i32, i32),
    Inside(usize),
}

#[derive(Clone, Copy)]
enum Grab {
    None,
    Move { win: usize, dx: i32, dy: i32, from: (i32, i32), moving: bool },
    Size { win: usize, side: (i32, i32), start: Rect, from: (i32, i32) },
    App(usize),
    Press(Spot),
}

#[derive(Default)]
struct Apps {
    notes: Notes,
    calc: Calc,
    storms: Storms,
    cost: Cost,
}

impl Apps {
    fn get(&self, i: usize) -> &dyn App {
        [&self.notes as &dyn App, &self.calc, &self.storms, &self.cost][i]
    }
    fn of(&mut self, i: usize) -> &mut dyn App {
        match i {
            0 => &mut self.notes,
            1 => &mut self.calc,
            2 => &mut self.storms,
            _ => &mut self.cost,
        }
    }
}

pub struct Desk {
    screen: Rect,
    scale: f32,
    night: bool,
    order: Order,
    pixels: Vec<u32>,
    fonts: Fonts,
    chart: Chart,
    apps: Apps,
    wins: [Win; APPS],
    /// Windows from the back to the front.
    stack: Vec<usize>,
    focus: Option<usize>,
    /// The line of the menu that is lit, while the menu is open.
    menu: Option<usize>,
    grab: Grab,
    hot: Spot,
    pointer: (i32, i32),
    dirty: Dirty,
    drawn: Vec<Rect>,
    work: Work,
    looked: f64,
    unseen: bool,
    now: f64,
    pub shift: bool,
    pub copied: Option<String>,
}

const LINES: usize = APPS + 2;

impl Desk {
    /// `now` is the local time in milliseconds since 1970.
    pub fn new(w: i32, h: i32, scale: f32, order: Order, now: f64) -> Self {
        let win = || Win { rect: Rect::default(), free: Rect::default(), fit: Fit::Free, open: false, hidden: false };
        let mut d = Self {
            screen: Rect::default(),
            scale: 1.0,
            night: false,
            order,
            pixels: Vec::new(),
            fonts: Fonts::default(),
            chart: Chart::new(1, 1, 1.0, 0),
            apps: Apps::default(),
            wins: [win(), win(), win(), win()],
            stack: Vec::new(),
            focus: None,
            menu: None,
            grab: Grab::None,
            hot: Spot::Nothing,
            pointer: (-1, -1),
            dirty: Dirty::default(),
            drawn: Vec::new(),
            work: Work::default(),
            looked: f64::MIN,
            unseen: false,
            now,
            shift: false,
            copied: None,
        };
        d.resize(w, h, scale);
        d
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
    pub fn size(&self) -> (i32, i32) {
        (self.screen.w, self.screen.h)
    }
    /// What the user wrote, for the host to keep. `None` if it hasn't changed since the last call.
    pub fn note(&mut self) -> Option<String> {
        std::mem::take(&mut self.apps.notes.changed).then(|| self.apps.notes.read())
    }
    pub fn set_note(&mut self, text: &str) {
        self.apps.notes.load(text);
        self.refit(0);
    }
    pub fn is_night(&self) -> bool {
        self.night
    }

    fn u(&self, points: i32) -> i32 {
        (points as f32 * self.scale).round() as i32
    }

    pub fn resize(&mut self, w: i32, h: i32, scale: f32) {
        let (w, h) = (w.max(1), h.max(1));
        if self.screen == Rect::new(0, 0, w, h) && self.scale == scale {
            return;
        }
        let k = scale / self.scale;
        self.screen = Rect::new(0, 0, w, h);
        self.scale = scale;
        self.pixels = vec![0; (w * h) as usize];
        self.chart = Chart::new(w, h, scale, self.day());
        self.work = Work { screen: self.screen, ..Work::default() };
        self.grab = Grab::None;
        for i in 0..APPS {
            let grow = |r: Rect| Rect::new((r.x as f32 * k) as i32, (r.y as f32 * k) as i32, (r.w as f32 * k) as i32, (r.h as f32 * k) as i32);
            self.wins[i].rect = grow(self.wins[i].rect);
            self.wins[i].free = grow(self.wins[i].free);
            if self.wins[i].open {
                let r = self.place(i);
                self.set_rect(i, r);
                self.refit(i);
            }
        }
        self.dirty.add(self.screen);
    }

    fn day(&self) -> i64 {
        (self.now / 86_400_000.0).floor() as i64
    }
    fn minute(&self) -> i64 {
        (self.now / 60_000.0).floor() as i64
    }

    /// Tells the desktop what time it is.
    pub fn tick(&mut self, now: f64) {
        let before = (self.day(), self.minute());
        self.now = now;
        if self.minute() != before.1 {
            self.dirty.add(self.clock());
        }
        if self.day() != before.0 {
            self.chart = Chart::new(self.screen.w, self.screen.h, self.scale, self.day());
            self.dirty.add(self.screen);
        }
    }

    /// Milliseconds until something will change without an event: the clock, or the Cost window.
    pub fn wait(&self) -> f64 {
        let clock = 60_000.0 - self.now.rem_euclid(60_000.0);
        if self.unseen && self.shows(3) { clock.min((self.looked + LOOK - self.now).clamp(0.0, LOOK)) } else { clock }
    }

    /// Draws what changed and says where. Nothing changed: nothing drawn, and an empty list.
    pub fn frame(&mut self) -> &[Rect] {
        let mut drawn = self.dirty.take(self.screen);
        self.draw(&drawn);
        if !drawn.is_empty() {
            self.work.add(&drawn);
            self.unseen = true;
        }
        let since = self.now - self.looked;
        if self.unseen && self.shows(3) && !(0.0..LOOK).contains(&since) {
            (self.looked, self.unseen) = (self.now, false);
            let work = std::mem::take(&mut self.work);
            self.with(3, |a, ctx| a.cost.update(ctx, &work));
            self.work = work;
            let own = self.dirty.take(self.screen);
            self.draw(&own);
            drawn.extend(own);
        }
        self.drawn = drawn;
        &self.drawn
    }

    /// Everything, from nothing. Tests compare it with what the small drawings add up to.
    pub fn whole(&mut self) -> Vec<u32> {
        let kept = self.pixels.clone();
        self.pixels.fill(0x00AB_CDEF);
        self.draw(&[self.screen]);
        std::mem::replace(&mut self.pixels, kept)
    }

    fn shows(&self, i: usize) -> bool {
        self.wins[i].open && !self.wins[i].hidden
    }

    fn with(&mut self, i: usize, act: impl FnOnce(&mut Apps, &mut Ctx)) {
        let area = self.inside(self.wins[i].rect);
        let mut dirty = Dirty::default();
        let mut ctx = Ctx { area, dirty: &mut dirty, fonts: &self.fonts, scale: self.scale, copied: &mut self.copied, shift: self.shift, seed: self.now as u64 };
        act(&mut self.apps, &mut ctx);
        if self.shows(i) {
            for r in dirty.take(area) {
                self.dirty.add(r);
            }
        }
    }

    fn refit(&mut self, i: usize) {
        self.with(i, |a, ctx| {
            a.of(i).resized(ctx);
            ctx.dirty.add(ctx.area);
        });
    }

    // Where things are.

    fn desk(&self) -> Rect {
        Rect::new(0, 0, self.screen.w, (self.screen.h - self.u(BAR)).max(1))
    }
    fn bar(&self) -> Rect {
        let y = self.desk().bottom();
        Rect::new(0, y, self.screen.w, self.screen.h - y)
    }
    fn start(&self) -> Rect {
        let b = self.bar();
        Rect::new(0, b.y, self.u(92), b.h)
    }
    fn clock(&self) -> Rect {
        let b = self.bar();
        Rect::new(b.w - self.u(66), b.y, self.u(66), b.h)
    }
    fn night_button(&self) -> Rect {
        let c = self.clock();
        Rect::new(c.x - self.u(40), c.y, self.u(40), c.h)
    }
    fn task(&self, i: usize) -> Rect {
        let n = (0..i).filter(|&k| self.wins[k].open).count() as i32;
        let all = self.wins.iter().filter(|w| w.open).count().max(1) as i32;
        let (from, to) = (self.start().right(), self.night_button().x);
        let w = ((to - from) / all).min(self.u(130)).max(0);
        Rect::new(from + n * w, self.bar().y, w, self.bar().h)
    }
    fn tasks(&self) -> Rect {
        let (from, to) = (self.start().right(), self.night_button().x);
        Rect::new(from, self.bar().y, to - from, self.bar().h)
    }
    fn menu_rect(&self) -> Rect {
        let h = self.u(38) * LINES as i32 + self.u(12);
        Rect::new(0, self.bar().y - h, self.u(232).min(self.screen.w), h)
    }
    fn menu_line(&self, i: usize) -> Rect {
        let m = self.menu_rect();
        Rect::new(m.x, m.y + self.u(6) + self.u(38) * i as i32, m.w, self.u(38))
    }
    fn icon(&self, i: usize) -> Rect {
        Rect::new(self.u(12), self.u(14) + self.u(88) * i as i32, self.u(84), self.u(78))
    }
    fn title(&self, r: Rect) -> Rect {
        Rect::new(r.x, r.y, r.w, self.u(TITLE))
    }
    fn inside(&self, r: Rect) -> Rect {
        let (b, t) = (self.u(1), self.u(TITLE));
        Rect::new(r.x + b, r.y + t, r.w - 2 * b, r.h - t - b)
    }
    fn button(&self, r: Rect, b: Button) -> Rect {
        let w = self.u(38);
        let n = match b {
            Button::Close => 1,
            Button::Full => 2,
            Button::Hide => 3,
        };
        Rect::new(r.right() - self.u(1) - w * n, r.y, w, self.u(TITLE))
    }

    fn spot(&self, x: i32, y: i32) -> Spot {
        if self.menu.is_some() && self.menu_rect().has(x, y) {
            return (0..LINES).find(|&i| self.menu_line(i).has(x, y)).map_or(Spot::Nothing, Spot::Menu);
        }
        if self.bar().has(x, y) {
            if self.start().has(x, y) {
                return Spot::Start;
            }
            if self.night_button().has(x, y) {
                return Spot::Night;
            }
            return (0..APPS).find(|&i| self.wins[i].open && self.task(i).has(x, y)).map_or(Spot::Nothing, Spot::Task);
        }
        let Some(i) = self.stack.iter().rev().copied().find(|&i| self.shows(i) && self.wins[i].rect.has(x, y)) else {
            return (0..APPS).find(|&i| self.icon(i).has(x, y)).map_or(Spot::Nothing, Spot::Icon);
        };
        let r = self.wins[i].rect;
        let (near, corner) = (self.u(5), self.u(16));
        if self.wins[i].fit == Fit::Free {
            let (l, t, e, b) = (x - r.x, y - r.y, r.right() - 1 - x, r.bottom() - 1 - y);
            if l.min(t).min(e).min(b) < near {
                let side = |a: i32, z: i32| if a < corner { -1 } else if z < corner { 1 } else { 0 };
                let (sx, sy) = (side(l, e), side(t, b));
                // Near a corner both sides move; elsewhere only the one that is touched.
                return if sx != 0 && sy != 0 { Spot::Edge(i, sx, sy) } else if l.min(e) < near { Spot::Edge(i, sx, 0) } else { Spot::Edge(i, 0, sy) };
            }
        }
        if let Some(b) = [Button::Close, Button::Full, Button::Hide].into_iter().find(|&b| self.button(r, b).has(x, y)) {
            return Spot::Button(i, b);
        }
        if self.title(r).has(x, y) { Spot::Title(i) } else { Spot::Inside(i) }
    }

    pub fn cursor(&self) -> Cursor {
        let side = match (self.grab, self.hot) {
            (Grab::Size { side, .. }, _) => side,
            (Grab::None, Spot::Edge(_, x, y)) => (x, y),
            (Grab::None | Grab::App(_), Spot::Inside(i)) if self.apps.get(i).is_text() => return Cursor::Text,
            _ => return Cursor::Arrow,
        };
        match side {
            (_, 0) => Cursor::Across,
            (0, _) => Cursor::Down,
            (a, b) if a == b => Cursor::Falling,
            _ => Cursor::Rising,
        }
    }

    // Moving windows about.

    fn least(&self, i: usize) -> (i32, i32) {
        let (w, h) = self.apps.get(i).least();
        (self.u(w + 2), self.u(h + TITLE + 1))
    }

    fn place(&self, i: usize) -> Rect {
        let d = self.desk();
        let half = d.w / 2;
        match self.wins[i].fit {
            Fit::Full => d,
            Fit::Left => Rect::new(0, 0, half, d.h),
            Fit::Right => Rect::new(half, 0, d.w - half, d.h),
            Fit::Free => {
                let (r, keep, least) = (self.wins[i].rect, self.u(90), self.least(i));
                let r = Rect::new(r.x, r.y, r.w.max(least.0), r.h.max(least.1));
                // The title stays in reach whatever happens.
                Rect::new(r.x.clamp((keep - r.w).min(0), (d.w - keep).max(0)), r.y.clamp(0, (d.h - self.u(TITLE)).max(0)), r.w, r.h)
            }
        }
    }

    fn set_rect(&mut self, i: usize, new: Rect) {
        let old = std::mem::replace(&mut self.wins[i].rect, new);
        if old != new {
            if self.shows(i) {
                self.dirty.add(old);
                self.dirty.add(new);
            }
            if (old.w, old.h) != (new.w, new.h) {
                self.refit(i);
            }
        }
    }

    fn set_fit(&mut self, i: usize, fit: Fit) {
        if self.wins[i].fit == fit {
            return;
        }
        if self.wins[i].fit == Fit::Free {
            self.wins[i].free = self.wins[i].rect;
        }
        self.wins[i].fit = fit;
        if fit == Fit::Free {
            let back = self.wins[i].free;
            self.set_rect(i, back);
        }
        let r = self.place(i);
        self.set_rect(i, r);
        // The middle button shows something else now.
        let title = self.title(r);
        self.dirty.add(title);
    }

    fn look_at(&mut self, i: Option<usize>) {
        let front = i.is_some() && self.stack.last() == i.as_ref();
        if self.focus == i && (front || i.is_none()) {
            return;
        }
        if let Some(old) = self.focus.filter(|&o| self.shows(o)) {
            let r = self.wins[old].rect;
            // Text windows also lose their caret.
            self.dirty.add(if self.apps.get(old).is_text() { r } else { self.title(r) });
        }
        self.focus = i;
        if let Some(i) = i {
            self.stack.retain(|&k| k != i);
            self.stack.push(i);
            self.dirty.add(self.wins[i].rect);
        }
        self.dirty.add(self.tasks());
    }

    fn next_down(&self) -> Option<usize> {
        self.stack.iter().rev().copied().find(|&i| self.shows(i))
    }

    pub fn open(&mut self, i: usize) {
        if !self.wins[i].open {
            let (w, h) = self.apps.get(i).size();
            let d = self.desk();
            let least = self.least(i);
            let (w, h) = (self.u(w + 2).min(d.w).max(least.0), self.u(h + TITLE + 1).min(d.h).max(least.1));
            // Each app has its own corner, so four windows on a big screen don't cover each other.
            let spare = (d.w - self.u(108) - w, d.h - h);
            let step = [(4, 10), (80, 6), (72, 92), (24, 94)][i];
            let x = if spare.0 > 0 { self.u(108) + spare.0 * step.0 / 100 } else { (d.w - w) / 2 };
            let w0 = &mut self.wins[i];
            (w0.open, w0.hidden, w0.fit) = (true, false, Fit::Free);
            w0.rect = Rect::new(x, spare.1.max(0) * step.1 / 100, w, h);
            self.stack.push(i);
            self.dirty.add(self.wins[i].rect);
            self.refit(i);
            self.unseen |= i == 3;
        } else if self.wins[i].hidden {
            self.wins[i].hidden = false;
            self.dirty.add(self.wins[i].rect);
        }
        self.look_at(Some(i));
    }

    fn hide(&mut self, i: usize, close: bool) {
        self.dirty.add(self.wins[i].rect);
        self.wins[i].hidden = true;
        if close {
            self.wins[i].open = false;
            self.stack.retain(|&k| k != i);
        }
        self.dirty.add(self.tasks());
        if self.focus == Some(i) {
            self.focus = None;
            self.look_at(self.next_down());
        }
    }

    /// Puts all the windows side by side.
    fn tile(&mut self) {
        let shown: Vec<usize> = (0..APPS).filter(|&i| self.shows(i)).collect();
        let d = self.desk();
        let cols = if shown.len() < 2 || d.w < self.u(700) { 1 } else { 2 };
        let rows = shown.len().div_ceil(cols) as i32;
        for (n, &i) in shown.iter().enumerate() {
            let (c, r) = (n as i32 % cols as i32, n as i32 / cols as i32);
            let (w, h, least) = (d.w / cols as i32, d.h / rows, self.least(i));
            self.set_fit(i, Fit::Free);
            self.set_rect(i, Rect::new(c * w, r * h, w.max(least.0), h.max(least.1)));
        }
    }

    fn set_menu(&mut self, menu: Option<usize>) {
        if self.menu.is_some() != menu.is_some() {
            self.dirty.add(self.menu_rect());
            self.dirty.add(self.start());
        } else if let (Some(a), Some(b)) = (self.menu, menu)
            && a != b
        {
            self.dirty.add(self.menu_line(a));
            self.dirty.add(self.menu_line(b));
        }
        self.menu = menu;
    }

    pub fn set_night(&mut self, night: bool) {
        if self.night != night {
            self.night = night;
            self.dirty.add(self.screen);
        }
    }

    fn choose(&mut self, line: usize) {
        self.set_menu(None);
        match line {
            i if i < APPS => self.open(i),
            APPS => self.tile(),
            _ => self.set_night(!self.night),
        }
    }

    // Events.

    fn light(&mut self, spot: Spot) {
        if self.hot == spot {
            return;
        }
        for s in [self.hot, spot] {
            if let Spot::Button(i, b) = s
                && self.shows(i)
            {
                self.dirty.add(self.button(self.wins[i].rect, b));
            }
            if let Spot::Icon(i) = s {
                self.dirty.add(self.icon(i));
            }
        }
        if let (Spot::Menu(i), true) = (spot, self.menu.is_some()) {
            self.set_menu(Some(i));
        }
        self.hot = spot;
    }

    pub fn mouse(&mut self, mouse: Mouse, x: i32, y: i32) {
        self.pointer = (x, y);
        let spot = self.spot(x, y);
        match mouse {
            Mouse::Move => self.moved(x, y, spot),
            Mouse::Down | Mouse::Right => {
                let right = mouse == Mouse::Right;
                self.light(spot);
                if self.menu.is_some() && !matches!(spot, Spot::Menu(_) | Spot::Start) {
                    self.set_menu(None);
                }
                if let Spot::Title(i) | Spot::Button(i, _) | Spot::Edge(i, ..) | Spot::Inside(i) = spot {
                    self.look_at(Some(i));
                } else if matches!(spot, Spot::Nothing | Spot::Icon(_)) {
                    self.look_at(None);
                }
                let r = |i: usize| self.wins[i].rect;
                match spot {
                    Spot::Inside(i) => {
                        self.with(i, |a, ctx| a.of(i).touch(ctx, if right { Touch::Right } else { Touch::Down }, x, y));
                        if !right {
                            self.grab = Grab::App(i);
                        }
                    }
                    _ if right => {}
                    Spot::Title(i) => self.grab = Grab::Move { win: i, dx: x - r(i).x, dy: y - r(i).y, from: (x, y), moving: false },
                    Spot::Edge(i, sx, sy) => self.grab = Grab::Size { win: i, side: (sx, sy), start: r(i), from: (x, y) },
                    Spot::Nothing => self.grab = Grab::None,
                    s => self.grab = Grab::Press(s),
                }
            }
            Mouse::Up => {
                match std::mem::replace(&mut self.grab, Grab::None) {
                    Grab::App(i) => self.with(i, |a, ctx| a.of(i).touch(ctx, Touch::Up, x, y)),
                    Grab::Move { win, moving: true, .. } => {
                        let edge = self.u(3);
                        if y < edge {
                            self.set_fit(win, Fit::Full);
                        } else if x < edge {
                            self.set_fit(win, Fit::Left);
                        } else if x >= self.screen.w - edge {
                            self.set_fit(win, Fit::Right);
                        }
                    }
                    Grab::Press(s) if s == spot => self.press(s),
                    _ => {}
                }
                let spot = self.spot(x, y);
                self.light(spot);
            }
        }
    }

    fn press(&mut self, spot: Spot) {
        match spot {
            Spot::Start => self.set_menu(if self.menu.is_some() { None } else { Some(0) }),
            Spot::Night => self.set_night(!self.night),
            Spot::Menu(i) => self.choose(i),
            Spot::Icon(i) => self.open(i),
            Spot::Task(i) if self.focus == Some(i) && self.shows(i) => self.hide(i, false),
            Spot::Task(i) => self.open(i),
            Spot::Button(i, Button::Close) => self.hide(i, true),
            Spot::Button(i, Button::Hide) => self.hide(i, false),
            Spot::Button(i, Button::Full) => self.set_fit(i, if self.wins[i].fit == Fit::Full { Fit::Free } else { Fit::Full }),
            _ => {}
        }
    }

    fn moved(&mut self, x: i32, y: i32, spot: Spot) {
        match self.grab {
            Grab::None => self.light(spot),
            Grab::Press(_) => {}
            Grab::App(i) => self.with(i, |a, ctx| a.of(i).touch(ctx, Touch::Drag, x, y)),
            Grab::Move { win, mut dx, dy, from, mut moving } => {
                if !moving && (x - from.0).abs().max((y - from.1).abs()) < self.u(4) {
                    return;
                }
                if !moving && self.wins[win].fit != Fit::Free {
                    // Pull it off the edge at its own size, still held at the same part of the title.
                    let (r, w) = (self.wins[win].rect, self.wins[win].free.w);
                    dx = (i64::from(dx) * i64::from(w) / i64::from(r.w.max(1))) as i32;
                    self.wins[win].free = Rect { x: x - dx, y: y - dy, ..self.wins[win].free };
                    self.set_fit(win, Fit::Free);
                }
                moving = true;
                self.grab = Grab::Move { win, dx, dy, from, moving };
                let (d, keep, r) = (self.desk(), self.u(90), self.wins[win].rect);
                let nx = (x - dx).clamp((keep - r.w).min(0), (d.w - keep).max(0));
                let ny = (y - dy).clamp(0, (d.h - self.u(TITLE)).max(0));
                self.set_rect(win, Rect::new(nx, ny, r.w, r.h));
            }
            Grab::Size { win, side, start: s, from } => {
                let (least, d) = (self.least(win), self.desk());
                let stretch = |side: i32, at: i32, len: i32, by: i32, least: i32, most: i32| match side {
                    1 => (at, (len + by).max(least)),
                    -1 => {
                        let by = by.min(len - least).max(most - at);
                        (at + by, len - by)
                    }
                    _ => (at, len),
                };
                let (nx, w) = stretch(side.0, s.x, s.w, x - from.0, least.0, i32::MIN / 2);
                let (ny, h) = stretch(side.1, s.y, s.h, y - from.1, least.1, 0);
                self.set_rect(win, Rect::new(nx, ny, w.min(d.w * 2), h.min(d.h * 2)));
            }
        }
    }

    pub fn double(&mut self, x: i32, y: i32) {
        if let Spot::Title(i) = self.spot(x, y) {
            self.grab = Grab::None;
            self.set_fit(i, if self.wins[i].fit == Fit::Free { Fit::Full } else { Fit::Free });
        }
    }

    /// The pointer left the screen, or the host stopped following it.
    pub fn leave(&mut self) {
        if matches!(self.grab, Grab::None) {
            self.light(Spot::Nothing);
        }
    }

    pub fn wheel(&mut self, lines: i32) {
        if let Spot::Inside(i) = self.spot(self.pointer.0, self.pointer.1) {
            self.with(i, |a, ctx| a.of(i).wheel(ctx, lines));
        }
    }

    pub fn key(&mut self, key: Key) {
        match (key, self.menu) {
            (Key::Menu, m) => self.set_menu(if m.is_some() { None } else { Some(0) }),
            (Key::Escape, Some(_)) => self.set_menu(None),
            (Key::Up, Some(i)) => self.set_menu(Some((i + LINES - 1) % LINES)),
            (Key::Down, Some(i)) => self.set_menu(Some((i + 1) % LINES)),
            (Key::Enter, Some(i)) => self.choose(i),
            (_, Some(_)) => {}
            (Key::Next, _) => {
                if let Some(&i) = self.stack.iter().find(|&&i| self.shows(i)) {
                    self.look_at(Some(i));
                }
            }
            _ => {
                if let Some(i) = self.focus {
                    self.with(i, |a, ctx| a.of(i).key(ctx, key));
                }
            }
        }
    }

    pub fn text(&mut self, text: &str) {
        if let (Some(i), None) = (self.focus, self.menu) {
            self.with(i, |a, ctx| a.of(i).text(ctx, text));
        }
    }

    // Drawing.

    fn draw(&mut self, rects: &[Rect]) {
        let mut pixels = std::mem::take(&mut self.pixels);
        for &r in rects {
            let mut c = Canvas { pixels: &mut pixels, width: self.screen.w, clip: r, fonts: &self.fonts, colors: Colors::chart(self.night, self.order), scale: self.scale };
            self.draw_part(&mut c);
        }
        self.pixels = pixels;
    }

    fn draw_part(&self, c: &mut Canvas) {
        let clip = c.clip;
        let shown: Vec<usize> = self.stack.iter().copied().filter(|&i| self.shows(i)).collect();
        // Whatever lies under a window that hides all of this part is not worth drawing.
        let first = shown.iter().rposition(|&i| self.wins[i].rect.covers(clip));
        if first.is_none() && !self.bar().covers(clip) {
            self.chart.paint(c);
            for i in 0..APPS {
                self.draw_icon(c, i);
            }
        }
        for &i in &shown[first.unwrap_or(0)..] {
            c.clip = self.wins[i].rect.meet(clip);
            if !c.clip.is_empty() {
                self.draw_window(c, i);
            }
        }
        c.clip = self.bar().meet(clip);
        if !c.clip.is_empty() {
            self.draw_bar(c);
        }
        if let Some(lit) = self.menu {
            c.clip = self.menu_rect().meet(clip);
            if !c.clip.is_empty() {
                self.draw_menu(c, lit);
            }
        }
        c.clip = clip;
    }

    fn draw_icon(&self, c: &mut Canvas, i: usize) {
        let r = self.icon(i);
        if r.meet(c.clip).is_empty() {
            return;
        }
        let side = c.u(44);
        let tile = Rect::new(r.x + (r.w - side) / 2, r.y + c.u(4), side, side);
        let on = self.hot == Spot::Icon(i);
        c.fill(tile, if on { c.colors.ink } else { c.colors.paper });
        c.frame(tile, c.u(1), c.colors.ink);
        let gap = c.u(9);
        c.strokes(tile.x + gap, tile.y + gap, side - 2 * gap, 1.8, self.apps.get(i).icon(), if on { c.colors.paper } else { c.colors.ink });
        // The name stands on a piece of clean ground, like the numbers on the map.
        let name = self.apps.get(i).name();
        let w = c.width_of(Face::Bold, 14.0, name) as i32 + c.u(8);
        let under = Rect::new(r.x + (r.w - w) / 2, tile.bottom() + c.u(5), w, c.u(20));
        c.fill(under, c.colors.ground);
        c.label(Face::Bold, 14.0, under, name, c.colors.ink);
    }

    fn draw_window(&self, c: &mut Canvas, i: usize) {
        let (r, focus) = (self.wins[i].rect, self.focus == Some(i));
        let app = self.apps.get(i);
        let title = self.title(r);
        let (ink, paper) = (c.colors.ink, c.colors.paper);
        c.fill(r, paper);
        c.frame(r, c.u(1), ink);
        let (front, back) = if focus { (paper, ink) } else { (ink, paper) };
        c.fill(title, back);
        if !focus {
            c.frame(title, c.u(1), ink);
        }
        let side = c.u(18);
        c.strokes(title.x + c.u(9), title.y + (title.h - side) / 2, side, 1.6, app.icon(), front);
        c.text(Face::Bold, 15.0, (title.x + c.u(35)) as f32, middle(title, 15.0 * c.scale), app.name(), front);
        for b in [Button::Hide, Button::Full, Button::Close] {
            let k = self.button(r, b);
            let on = self.hot == Spot::Button(i, b);
            if on {
                c.fill(k.inset(0), if b == Button::Close { c.colors.accent } else { c.colors.mark });
            }
            let color = match (on, b) {
                (true, Button::Close) => paper,
                (true, _) if self.night => paper.max(ink),
                (true, _) => ink,
                _ => front,
            };
            let lines: &[_] = match (b, self.wins[i].fit == Fit::Full) {
                (Button::Hide, _) => &[(6.0, 17.0, 18.0, 17.0)],
                (Button::Close, _) => &[(6.0, 6.0, 18.0, 18.0), (18.0, 6.0, 6.0, 18.0)],
                (Button::Full, false) => &[(6.0, 6.0, 18.0, 6.0), (18.0, 6.0, 18.0, 18.0), (18.0, 18.0, 6.0, 18.0), (6.0, 18.0, 6.0, 6.0)],
                (Button::Full, true) => &[(6.0, 10.0, 14.0, 10.0), (14.0, 10.0, 14.0, 18.0), (14.0, 18.0, 6.0, 18.0), (6.0, 18.0, 6.0, 10.0), (10.0, 6.0, 18.0, 6.0), (18.0, 6.0, 18.0, 14.0)],
            };
            c.strokes(k.x + (k.w - side) / 2, k.y + (k.h - side) / 2, side, 1.5, lines, color);
        }
        let (area, clip) = (self.inside(r), c.clip);
        c.clip = area.meet(clip);
        if !c.clip.is_empty() {
            app.paint(c, area, focus);
        }
        c.clip = clip;
    }

    fn draw_bar(&self, c: &mut Canvas) {
        let (b, clip) = (self.bar(), c.clip);
        let (ink, paper) = (c.colors.ink, c.colors.paper);
        c.fill(b, paper);
        let start = self.start();
        let (front, back) = if self.menu.is_some() { (paper, ink) } else { (ink, paper) };
        c.fill(start, back);
        // The mark is the sign for a calm: two circles.
        let (cx, cy) = (start.x as f32 + 24.0 * c.scale, start.y as f32 + start.h as f32 / 2.0);
        c.ring(start, cx, cy, 8.0 * c.scale, Some(1.8 * c.scale), front);
        c.ring(start, cx, cy, 3.6 * c.scale, Some(1.8 * c.scale), front);
        c.text(Face::Bold, 15.0, (start.x + c.u(41)) as f32, middle(start, 15.0 * c.scale), "Menu", front);
        for i in (0..APPS).filter(|&i| self.wins[i].open) {
            let t = self.task(i);
            c.clip = t.meet(clip);
            if c.clip.is_empty() {
                continue;
            }
            let on = self.focus == Some(i);
            if on {
                c.fill(Rect::new(t.x, b.bottom() - c.u(5), t.w - c.u(4), c.u(5)), c.colors.accent);
            }
            let side = c.u(18);
            let color = if self.wins[i].hidden { crate::paint::mix(paper, ink, 170) } else { ink };
            c.strokes(t.x + c.u(8), t.y + (t.h - side) / 2, side, 1.6, self.apps.get(i).icon(), color);
            if t.w > c.u(110) {
                c.text(Face::Regular, 15.0, (t.x + c.u(33)) as f32, middle(t, 15.0 * c.scale), self.apps.get(i).name(), color);
            }
        }
        c.clip = clip;
        // A sun or a moon: the chart it changes to.
        let n = self.night_button();
        let (cx, cy, s) = (n.x as f32 + n.w as f32 / 2.0, n.y as f32 + n.h as f32 / 2.0, c.scale);
        if self.night {
            c.ring(n, cx, cy, 4.2 * s, None, ink);
            let side = c.u(24);
            let ray = |a: f32| {
                let (x, y) = (a.cos(), a.sin());
                (12.0 + 7.0 * x, 12.0 + 7.0 * y, 12.0 + 9.5 * x, 12.0 + 9.5 * y)
            };
            let rays: Vec<_> = (0..8).map(|k| ray(k as f32 * std::f32::consts::FRAC_PI_4)).collect();
            c.strokes(n.x + (n.w - side) / 2, n.y + (n.h - side) / 2, side, 1.6, &rays, ink);
        } else {
            c.ring(n, cx, cy, 7.5 * s, None, ink);
            c.ring(n, cx + 4.0 * s, cy - 2.5 * s, 6.5 * s, None, paper);
        }
        let minute = self.minute().rem_euclid(1440);
        c.label(Face::Bold, 16.0, self.clock(), &format!("{:02}:{:02}", minute / 60, minute % 60), ink);
        c.fill(Rect::new(b.x, b.y, b.w, c.u(1)), ink);
    }

    fn draw_menu(&self, c: &mut Canvas, lit: usize) {
        let m = self.menu_rect();
        c.fill(m, c.colors.paper);
        for i in 0..LINES {
            let r = self.menu_line(i);
            let (front, back) = if i == lit { (c.colors.paper, c.colors.ink) } else { (c.colors.ink, c.colors.paper) };
            c.fill(r, back);
            let name = match i {
                APPS => "Put windows side by side",
                i if i > APPS && self.night => "Day chart",
                i if i > APPS => "Night chart",
                i => self.apps.get(i).name(),
            };
            let side = c.u(20);
            if i < APPS {
                c.strokes(r.x + c.u(14), r.y + (r.h - side) / 2, side, 1.6, self.apps.get(i).icon(), front);
            }
            c.text(Face::Regular, 16.0, (r.x + c.u(if i < APPS { 46 } else { 16 })) as f32, middle(r, 16.0 * c.scale), name, front);
        }
        c.fill(Rect::new(m.x, self.menu_line(APPS).y, m.w, c.u(1)), c.colors.ink);
        c.frame(m, c.u(1), c.colors.ink);
    }
}
