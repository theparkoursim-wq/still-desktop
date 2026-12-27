//! The bar and the start panel for a real system. The host says which windows and programs there
//! are. These only decide where things go and what a click means.

use std::rc::Rc;

use crate::{
    board::{Board, Cell, Other, Part, Picture, Put, Tone},
    paint::Order,
    rect::Rect,
};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub icon: Option<Rc<Picture>>,
    pub active: bool,
    pub calls: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct View {
    pub tasks: Vec<Task>,
    pub time: String,
    pub date: String,
    /// How full the battery is, and if it is charging.
    pub battery: Option<(u8, bool)>,
    pub open: bool,
    /// If there is a system bar to go back to for the tray icons.
    pub tray: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    Start,
    Task(u64),
    /// Tray icons are only on the system's own bar, so this shows it for a while.
    Tray,
    Battery,
    Clock,
    Nothing,
}

const START: &[(f32, f32, f32, f32)] = &[(4.0, 18.0, 8.0, 14.0), (8.0, 14.0, 12.0, 16.0), (12.0, 16.0, 20.0, 6.0), (4.0, 12.0, 8.0, 8.0), (8.0, 8.0, 12.0, 10.0), (12.0, 10.0, 15.0, 6.0)];
const UP: &[(f32, f32, f32, f32)] = &[(6.0, 15.0, 12.0, 9.0), (12.0, 9.0, 18.0, 15.0)];
const FIND: &[(f32, f32, f32, f32)] = &[
    (10.0, 4.0, 14.5, 6.0),
    (14.5, 6.0, 16.0, 10.0),
    (16.0, 10.0, 14.5, 14.0),
    (14.5, 14.0, 10.0, 16.0),
    (10.0, 16.0, 5.5, 14.0),
    (5.5, 14.0, 4.0, 10.0),
    (4.0, 10.0, 5.5, 6.0),
    (5.5, 6.0, 10.0, 4.0),
    (14.5, 14.5, 20.0, 20.0),
];

fn words(at: Rect, text: &str, size: f32, bold: bool, tone: Tone) -> Part {
    Part { at, put: Put::Words { text: text.into(), size, bold, tone, right: false } }
}

pub struct Bar {
    pub board: Board<On>,
    view: View,
    over: Option<On>,
}

impl Bar {
    pub fn new(w: i32, h: i32, scale: f32, night: bool, other: Option<Other>) -> Self {
        let mut b = Self { board: Board::new(w, h, scale, night, Order::Rgb, other), view: View::default(), over: None };
        b.lay();
        b
    }

    pub fn resize(&mut self, w: i32, h: i32, scale: f32, night: bool) {
        self.board.resize(w, h, scale, night);
        self.lay();
    }

    pub fn set(&mut self, view: View) {
        if view != self.view {
            self.view = view;
            self.lay();
        }
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// The pointer is here, or has left.
    pub fn over(&mut self, at: Option<(i32, i32)>) {
        let now = at.and_then(|(x, y)| self.board.at(x, y));
        if now != self.over {
            self.over = now;
            self.lay();
        }
    }

    fn lay(&mut self) {
        let (w, h) = self.board.size();
        let u = |n| self.board.u(n);
        let mut cells = Vec::new();
        let line = |r: Rect, on: bool| Part { at: Rect::new(r.x, r.y, r.w, if on { u(3) } else { u(1) }), put: Put::Fill(if on { Tone::Accent } else { Tone::Mark }) };
        let ground = |key| {
            if self.over == Some(key) { Tone::Ground } else { Tone::Paper }
        };
        let middle = |r: Rect, side: i32| Rect::new(r.x + (r.w - side) / 2, r.y + (r.h - side) / 2, side, side);

        // From the right: the clock, the battery and the way to the system's own bar.
        let mut right = w;
        let mut take = |n: i32| {
            let wide = n.min(right);
            right -= wide;
            Rect::new(right, 0, wide, h)
        };
        // Hours are longer in some languages: `10:42 p. m.`
        let long = self.board.width_of(&self.view.time, 14.0, true).max(self.board.width_of(&self.view.date, 14.0, false));
        let clock = take((long + u(18)).max(u(64)));
        let inner = Rect::new(clock.x + u(6), clock.y, (clock.w - u(16)).max(0), clock.h);
        let half = |r: Rect, low: bool| Rect::new(r.x, r.y + u(4) + if low { (r.h - u(8)) / 2 } else { 0 }, r.w, (r.h - u(8)) / 2);
        let to_right = |at, text: &str, bold| Part { at, put: Put::Words { text: text.into(), size: 14.0, bold, tone: Tone::Ink, right: true } };
        cells.push(Cell {
            key: On::Clock,
            rect: clock,
            ground: ground(On::Clock),
            parts: vec![line(clock, false), to_right(half(inner, false), &self.view.time, true), to_right(half(inner, true), &self.view.date, false)],
        });
        if let Some((full, charging)) = self.view.battery {
            let r = take(u(58));
            let low = full <= 15 && !charging;
            let text = format!("{full}%{}", if charging { "+" } else { "" });
            cells.push(Cell {
                key: On::Battery,
                rect: r,
                ground: ground(On::Battery),
                parts: vec![line(r, false), words(Rect::new(r.x + u(8), r.y, r.w - u(8), r.h), &text, 14.0, low, if low { Tone::Accent } else { Tone::Ink })],
            });
        }
        if self.view.tray {
            let tray = take(u(36));
            cells.push(Cell { key: On::Tray, rect: tray, ground: ground(On::Tray), parts: vec![line(tray, false), Part { at: middle(tray, u(20)), put: Put::Strokes(UP, Tone::Ink) }] });
        }

        let start = Rect::new(0, 0, u(54).min(right), h);
        let (back, ink) = if self.view.open { (Tone::Ink, Tone::Paper) } else { (ground(On::Start), Tone::Ink) };
        cells.push(Cell { key: On::Start, rect: start, ground: back, parts: vec![line(start, false), Part { at: middle(start, u(26)), put: Put::Strokes(START, ink) }] });

        // The windows share what is left. When it gets tight, only the icons stay.
        let room = (right - start.right()).max(0);
        let many = self.view.tasks.len().max(1) as i32;
        let wide = (room / many).min(u(190)).max(u(46));
        let fits = (room / wide.max(1)) as usize;
        // The window in use always has its place.
        let used = self.view.tasks.iter().position(|t| t.active).unwrap_or(0);
        let skip = (used + 1).saturating_sub(fits);
        for (i, t) in self.view.tasks.iter().skip(skip).take(fits).enumerate() {
            let r = Rect::new(start.right() + wide * i as i32, 0, wide, h);
            let key = On::Task(t.id);
            let mut parts = vec![line(r, t.active || t.calls)];
            let side = u(24);
            let named = wide >= u(92);
            let icon = Rect::new(if named { r.x + u(10) } else { r.x + (r.w - side) / 2 }, r.y + (r.h - side) / 2, side, side);
            parts.push(match &t.icon {
                Some(p) => Part { at: icon, put: Put::Picture(p.clone()) },
                None => words(icon, &t.title.chars().take(1).collect::<String>().to_uppercase(), 18.0, true, Tone::Ink),
            });
            if named {
                parts.push(words(Rect::new(icon.right() + u(8), r.y, r.right() - icon.right() - u(16), r.h), &t.title, 15.0, t.active || t.calls, Tone::Ink));
            }
            cells.push(Cell { key, rect: r, ground: if t.active { Tone::Ground } else { ground(key) }, parts });
        }
        let end = start.right() + wide * self.view.tasks.len().min(fits) as i32;
        let rest = Rect::new(end, 0, (right - end).max(0), h);
        cells.push(Cell { key: On::Nothing, rect: rest, ground: Tone::Paper, parts: vec![line(rest, false)] });
        self.board.show(cells);
    }
}

/// What the panel can do besides opening programs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Find,
    App(usize),
    /// Change between trying Still and using it as the bar.
    Swap,
    /// What starts with the system.
    Light,
    Quit,
}

pub struct Start {
    pub board: Board<Pick>,
    /// Names in the order of the alphabet, without accents, and as they are.
    names: Vec<(String, String)>,
    icons: Vec<Option<Rc<Picture>>>,
    query: String,
    found: Vec<usize>,
    at: usize,
    top: usize,
    over: Option<Pick>,
    pub swap: String,
}

/// Small letters without accents, so that `musica` finds `Música`.
pub fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

const HEAD: i32 = 60;
const LINE: i32 = 40;
const FOOT: i32 = 44;

impl Start {
    pub fn new(w: i32, h: i32, scale: f32, night: bool, other: Option<Other>) -> Self {
        let mut s = Self {
            board: Board::new(w, h, scale, night, Order::Rgb, other),
            names: Vec::new(),
            icons: Vec::new(),
            query: String::new(),
            found: Vec::new(),
            at: 0,
            top: 0,
            over: None,
            swap: String::new(),
        };
        s.find();
        s
    }

    pub fn resize(&mut self, w: i32, h: i32, scale: f32, night: bool) {
        self.board.resize(w, h, scale, night);
        self.lay();
    }

    /// Something else was drawn over it.
    pub fn redraw(&mut self) {
        self.board.all();
    }

    /// The programs, in the order that `Pick::App` counts them.
    pub fn set_names(&mut self, names: &[String]) {
        self.names = names.iter().map(|n| (plain(n), n.clone())).collect();
        self.icons = vec![None; names.len()];
        self.find();
    }

    pub fn set_icon(&mut self, i: usize, icon: Rc<Picture>) {
        self.icons[i] = Some(icon);
        self.lay();
    }

    /// The programs on the screen that have no icon yet.
    pub fn bare(&self) -> Vec<usize> {
        self.found.iter().skip(self.top).take(self.lines()).copied().filter(|&i| self.icons[i].is_none()).collect()
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.over = None;
        self.find();
    }

    pub fn text(&mut self, text: &str) {
        self.query.extend(text.chars().filter(|c| !c.is_control()));
        self.find();
    }

    pub fn back(&mut self) {
        self.query.pop();
        self.find();
    }

    pub fn step(&mut self, by: i32) {
        self.at = (self.at as i32 + by).clamp(0, self.found.len().max(1) as i32 - 1) as usize;
        self.top = self.top.clamp((self.at + 1).saturating_sub(self.lines().max(1)), self.at);
        self.lay();
    }

    pub fn wheel(&mut self, by: i32) {
        let most = self.found.len().saturating_sub(self.lines()) as i32;
        self.top = (self.top as i32 + by).clamp(0, most) as usize;
        self.lay();
    }

    pub fn over(&mut self, at: Option<(i32, i32)>) {
        let now = at.and_then(|(x, y)| self.board.at(x, y));
        if now != self.over {
            self.over = now;
            self.lay();
        }
    }

    /// The program that Enter opens.
    pub fn chosen(&self) -> Option<usize> {
        self.found.get(self.at).copied()
    }

    /// Programs that start with what was typed come first, then those with a word that does.
    fn find(&mut self) {
        let q = plain(self.query.trim());
        let rank = |n: &str| {
            if n.starts_with(&q) {
                Some(0)
            } else if n.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) {
                Some(1)
            } else {
                n.contains(&q).then_some(2)
            }
        };
        let mut all: Vec<(u8, usize)> = self.names.iter().enumerate().filter_map(|(i, n)| Some((rank(&n.0)?, i))).collect();
        all.sort_by(|a, b| (a.0, &self.names[a.1].0).cmp(&(b.0, &self.names[b.1].0)));
        self.found = all.into_iter().map(|a| a.1).collect();
        (self.at, self.top) = (0, 0);
        self.lay();
    }

    fn lines(&self) -> usize {
        ((self.board.size().1 - self.board.u(HEAD) - self.board.u(FOOT)) / self.board.u(LINE).max(1)).max(0) as usize
    }

    fn lay(&mut self) {
        let (w, h) = self.board.size();
        let u = |n| self.board.u(n);
        let mut cells = Vec::new();
        let head = Rect::new(0, 0, w, u(HEAD));
        let (text, tone) = if self.query.is_empty() { ("Find a program", Tone::Soft) } else { (self.query.as_str(), Tone::Ink) };
        cells.push(Cell {
            key: Pick::Find,
            rect: head,
            ground: Tone::Paper,
            parts: vec![
                Part { at: Rect::new(u(16), u(19), u(22), u(22)), put: Put::Strokes(FIND, Tone::Ink) },
                words(Rect::new(u(52), 0, w - u(64), head.h), text, 20.0, false, tone),
                Part { at: Rect::new(0, head.h - u(1), w, u(1)), put: Put::Fill(Tone::Mark) },
            ],
        });
        for (n, &i) in self.found.iter().skip(self.top).take(self.lines()).enumerate() {
            let r = Rect::new(0, head.h + u(LINE) * n as i32, w, u(LINE));
            let key = Pick::App(i);
            let lit = self.top + n == self.at;
            let name = &self.names[i].1;
            let icon = Rect::new(u(16), r.y + (r.h - u(24)) / 2, u(24), u(24));
            cells.push(Cell {
                key,
                rect: r,
                ground: if lit || self.over == Some(key) { Tone::Ground } else { Tone::Paper },
                parts: vec![
                    Part {
                        at: Rect::new(0, r.y, u(3), r.h),
                        put: Put::Fill(if lit {
                            Tone::Accent
                        } else if self.over == Some(key) {
                            Tone::Ground
                        } else {
                            Tone::Paper
                        }),
                    },
                    match &self.icons[i] {
                        Some(p) => Part { at: icon, put: Put::Picture(p.clone()) },
                        None => words(icon, &name.chars().take(1).collect::<String>().to_uppercase(), 18.0, true, Tone::Soft),
                    },
                    words(Rect::new(u(52), r.y, w - u(64), r.h), name, 16.0, lit, Tone::Ink),
                ],
            });
        }
        let foot = |from: i32, to: i32| Rect::new(from.max(0), h - u(FOOT), (to - from.max(0)).max(0), u(FOOT));
        let (quit, light) = (w - u(92), w - u(92) - u(82));
        for (key, r, text) in [(Pick::Swap, foot(0, light), self.swap.as_str()), (Pick::Light, foot(light, quit), "Lighten"), (Pick::Quit, foot(quit, w), "Quit Still")] {
            cells.push(Cell {
                key,
                rect: r,
                ground: if self.over == Some(key) { Tone::Ground } else { Tone::Paper },
                parts: vec![Part { at: Rect::new(r.x, r.y, r.w, u(1)), put: Put::Fill(Tone::Mark) }, words(Rect::new(r.x + u(16), r.y, r.w - u(18), r.h), text, 14.0, true, Tone::Ink)],
            });
        }
        self.board.show(cells);
    }
}

/// A program that starts with the system.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Item {
    pub name: String,
    pub on: bool,
    /// The memory it uses now, in MB.
    pub using: u64,
    /// Changing it needs an administrator.
    pub admin: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Nothing,
    Item(usize),
    Undo,
    Back,
}

/// The page with the switches.
pub struct Light {
    pub board: Board<Choice>,
    items: Vec<Item>,
    /// How many are not as they were.
    changed: usize,
    top: usize,
    over: Option<Choice>,
}

impl Light {
    pub fn new(w: i32, h: i32, scale: f32, night: bool, other: Option<Other>) -> Self {
        let mut l = Self { board: Board::new(w, h, scale, night, Order::Rgb, other), items: Vec::new(), changed: 0, top: 0, over: None };
        l.lay();
        l
    }

    /// The items keep their places while the page is open, so that nothing moves under the pointer.
    pub fn set(&mut self, items: Vec<Item>, changed: usize) {
        (self.items, self.changed) = (items, changed);
        self.wheel(0);
    }

    pub fn wheel(&mut self, by: i32) {
        let most = self.items.len().saturating_sub(self.lines()) as i32;
        self.top = (self.top as i32 + by).clamp(0, most) as usize;
        self.lay();
    }

    pub fn over(&mut self, at: Option<(i32, i32)>) {
        let now = at.and_then(|(x, y)| self.board.at(x, y));
        if now != self.over {
            self.over = now;
            self.lay();
        }
    }

    fn lines(&self) -> usize {
        ((self.board.size().1 - self.board.u(HEAD) - self.board.u(FOOT)) / self.board.u(LINE).max(1)).max(0) as usize
    }

    fn lay(&mut self) {
        let (w, h) = self.board.size();
        let u = |n| self.board.u(n);
        let ground = |key| if self.over == Some(key) { Tone::Ground } else { Tone::Paper };
        let on = self.items.iter().filter(|i| i.on);
        let about = format!("{} of {} on. They use {} MB now", on.clone().count(), self.items.len(), on.map(|i| i.using).sum::<u64>());
        let line = |r: Rect| Part { at: r, put: Put::Fill(Tone::Mark) };
        let mut cells = vec![Cell {
            key: Choice::Nothing,
            rect: Rect::new(0, 0, w, u(HEAD)),
            ground: Tone::Paper,
            parts: vec![
                words(Rect::new(u(16), u(6), w - u(32), u(28)), "Starts with Windows", 20.0, true, Tone::Ink),
                words(Rect::new(u(16), u(32), w - u(32), u(20)), &about, 14.0, false, Tone::Soft),
                line(Rect::new(0, u(HEAD) - u(1), w, u(1))),
            ],
        }];
        for (n, i) in self.items.iter().enumerate().skip(self.top).take(self.lines()) {
            let r = Rect::new(0, u(HEAD) + u(LINE) * (n - self.top) as i32, w, u(LINE));
            let knob = Rect::new(w - u(50), r.y + (r.h - u(18)) / 2, u(34), u(18));
            let using = Rect::new(knob.x - u(84), r.y, u(72), r.h);
            let dot = Rect::new(if i.on { knob.right() - u(15) } else { knob.x + u(3) }, knob.y + u(3), u(12), u(12));
            let name = if i.admin { format!("{} (admin)", i.name) } else { i.name.clone() };
            let text = if i.using > 0 { format!("{} MB", i.using) } else { String::new() };
            cells.push(Cell {
                key: Choice::Item(n),
                rect: r,
                ground: ground(Choice::Item(n)),
                parts: vec![
                    words(Rect::new(u(16), r.y, (using.x - u(20)).max(0), r.h), &name, 16.0, false, if i.on { Tone::Ink } else { Tone::Soft }),
                    Part { at: using, put: Put::Words { text, size: 14.0, bold: false, tone: Tone::Soft, right: true } },
                    Part { at: knob, put: Put::Fill(if i.on { Tone::Ink } else { Tone::Mark }) },
                    Part { at: dot, put: Put::Fill(Tone::Paper) },
                ],
            });
        }
        let back = (w - u(92)).max(0);
        let undo = match self.changed {
            0 => "Nothing changed".to_string(),
            n => format!("Put {n} back as before"),
        };
        for (key, r, text, tone) in [
            (Choice::Undo, Rect::new(0, h - u(FOOT), back, u(FOOT)), undo.as_str(), if self.changed == 0 { Tone::Soft } else { Tone::Ink }),
            (Choice::Back, Rect::new(back, h - u(FOOT), w - back, u(FOOT)), "Back", Tone::Ink),
        ] {
            cells.push(Cell { key, rect: r, ground: ground(key), parts: vec![line(Rect::new(r.x, r.y, r.w, u(1))), words(Rect::new(r.x + u(16), r.y, r.w - u(18), r.h), text, 14.0, true, tone)] });
        }
        self.board.show(cells);
    }
}
