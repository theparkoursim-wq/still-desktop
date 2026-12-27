//! The bar and the start panel keep the same promise as the desktop: small drawings leave the
//! picture that a full drawing makes.

use std::rc::Rc;

use still_core::{
    Board, Mask, Picture,
    shell::{Bar, Choice, Item, Light, On, Pick, Start, Task, View},
};

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }
}

fn same<K: Copy + PartialEq>(b: &mut Board<K>, what: &str) {
    let before = b.pixels().to_vec();
    let w = b.size().0;
    let drawn = b.frame().to_vec();
    for (i, (old, new)) in before.iter().zip(b.pixels()).enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        assert!(old == new || drawn.iter().any(|r| r.has(x, y)), "{what}: {x},{y} changed and wasn't reported");
    }
    assert!(b.whole() == b.pixels(), "{what}: not the full picture");
    assert!(b.frame().is_empty(), "{what}: drawn twice");
}

fn picture(r: &mut Dice) -> Rc<Picture> {
    let side = 8 + r.below(30);
    let pixels = (0..side * side)
        .map(|_| {
            let a = r.below(256) as u32;
            let c = |r: &mut Dice| r.below(a as i32 + 1) as u32;
            a << 24 | c(r) << 16 | c(r) << 8 | c(r)
        })
        .collect();
    Rc::new(Picture { w: side, h: side, pixels })
}

fn other(text: &str, size: f32, _: bool) -> Option<Mask> {
    let (w, h) = (text.chars().count() as i32 * size as i32, size as i32);
    Some(Mask { x: 0, y: -h, w, h, cover: (0..w * h).map(|i| (i % 256) as u8).collect() })
}

const TITLES: [&str; 6] = ["Notes", "A very long title of a window that can't fit in its place at all", "Música — Reproductor", "会議の資料", "", "🦜 parrot"];

#[test]
fn the_bar_draws_only_what_changed() {
    for seed in 1..30u64 {
        let mut r = Dice(seed * 7919);
        let scale = [1.0, 1.25, 1.5, 2.0][r.below(4) as usize];
        let mut bar = Bar::new(1 + r.below(1900), 48, scale, false, Some(other));
        for step in 0..60 {
            let mut v = bar.view().clone();
            match r.below(8) {
                0 => {
                    v.tasks.insert(0, Task { id: r.0, title: TITLES[r.below(6) as usize].into(), icon: (r.below(3) > 0).then(|| picture(&mut r)), active: false, calls: false });
                }
                1 if !v.tasks.is_empty() => drop(v.tasks.remove(r.below(v.tasks.len() as i32) as usize)),
                2 | 3 if !v.tasks.is_empty() => {
                    let n = r.below(v.tasks.len() as i32) as usize;
                    v.tasks.iter_mut().enumerate().for_each(|(i, t)| t.active = i == n);
                }
                4 => v.time = format!("{}:{:02}", r.below(24), r.below(60)),
                5 => v.battery = (r.below(4) > 0).then(|| (r.below(101) as u8, r.below(2) == 0)),
                6 => bar.resize(1 + r.below(1900), 30 + r.below(60), scale, r.below(2) == 0),
                _ => (v.open, v.tray) = (!v.open, r.below(2) == 0),
            }
            bar.set(v);
            let at = (r.below(bar.board.size().0), r.below(48));
            bar.over((r.below(5) > 0).then_some(at));
            same(&mut bar.board, &format!("seed {seed} step {step}"));
        }
    }
}

#[test]
fn a_new_minute_draws_only_the_clock() {
    let mut bar = Bar::new(1920, 48, 1.0, false, None);
    let v = |time: &str| View { time: time.into(), tasks: vec![Task { id: 1, title: "Notes".into(), ..Task::default() }], ..View::default() };
    bar.set(v("10:41"));
    bar.board.frame();
    bar.set(v("10:42"));
    let drawn: Vec<_> = bar.board.frame().to_vec();
    assert_eq!(drawn.len(), 1);
    assert!(drawn[0].w <= 82, "{drawn:?}");
}

#[test]
fn the_clock_has_room_for_long_hours() {
    let wide = |time: &str| {
        let mut bar = Bar::new(1920, 48, 1.0, false, None);
        bar.set(View { time: time.into(), date: "26/12/2026".into(), ..View::default() });
        (0..1920).filter(|&x| bar.board.at(x, 20) == Some(On::Clock)).count() as i32 - bar.board.width_of(time, 14.0, true)
    };
    assert!(wide("9:41") >= 16);
    assert!(wide("10:42 p. m.") >= 16);
}

#[test]
fn the_window_in_use_is_always_on_the_bar() {
    let mut bar = Bar::new(600, 48, 1.0, false, None);
    let tasks: Vec<Task> = (0..40).map(|i| Task { id: i, title: format!("{i}"), active: i == 39, ..Task::default() }).collect();
    bar.set(View { tasks, ..View::default() });
    assert!((0..600).any(|x| bar.board.at(x, 20) == Some(On::Task(39))));
    assert!((0..600).all(|x| bar.board.at(x, 20).is_some()));
}

#[test]
fn finds_programs() {
    let mut s = Start::new(380, 520, 1.0, false, None);
    s.set_names(&["Paint", "Música", "Print Shop", "Word", "WordPad", "My Paint", "Repaint"].map(String::from));
    s.text("musica");
    assert_eq!(s.chosen(), Some(1));
    s.clear();
    s.text("PAINT");
    let mut order = vec![s.chosen()];
    for _ in 0..3 {
        s.step(1);
        order.push(s.chosen());
    }
    assert_eq!(order, [Some(0), Some(5), Some(6), Some(6)]);
    s.text("zzz");
    assert_eq!(s.chosen(), None);
}

#[test]
fn the_panel_draws_only_what_changed() {
    for seed in 1..30u64 {
        let mut r = Dice(seed * 104_729);
        let mut s = Start::new(380, 100 + r.below(500), [1.0, 1.5][r.below(2) as usize], seed % 2 == 0, Some(other));
        s.set_names(&(0..r.below(60)).map(|i| format!("{} {i}", TITLES[i as usize % 6])).collect::<Vec<_>>());
        for step in 0..60 {
            match r.below(7) {
                0 => s.text(["a", "n", "o", "é", "1"][r.below(5) as usize]),
                1 | 2 => s.back(),
                3 => s.step(r.below(9) - 4),
                4 => s.wheel(r.below(9) - 4),
                5 => {
                    for i in s.bare() {
                        s.set_icon(i, picture(&mut r));
                    }
                }
                _ => s.over(Some((r.below(380), r.below(600)))),
            }
            same(&mut s.board, &format!("seed {seed} step {step}"));
        }
        assert!(s.board.at(20, s.board.size().1 - 5) == Some(Pick::Swap));
    }
}

#[test]
fn the_switches_draw_only_what_changed() {
    for seed in 1..30u64 {
        let mut r = Dice(seed * 15_485_863);
        let mut l = Light::new(380, 110 + r.below(500), [1.0, 1.25, 1.5][r.below(3) as usize], seed % 2 == 0, Some(other));
        let mut items: Vec<Item> = (0..r.below(30)).map(|i| Item { name: TITLES[i as usize % 6].into(), on: r.below(2) == 0, using: r.below(3000) as u64, admin: r.below(2) == 0 }).collect();
        for step in 0..60 {
            match r.below(4) {
                0 if !items.is_empty() => {
                    let n = r.below(items.len() as i32) as usize;
                    items[n].on ^= true;
                }
                1 => l.wheel(r.below(9) - 4),
                2 => l.over(Some((r.below(380), r.below(600)))),
                _ => l.over(None),
            }
            l.set(items.clone(), r.below(3) as usize);
            same(&mut l.board, &format!("seed {seed} step {step}"));
        }
        let h = l.board.size().1;
        assert_eq!((l.board.at(20, h - 5), l.board.at(370, h - 5)), (Some(Choice::Undo), Some(Choice::Back)));
    }
}
