use still_core::{Desk, Key, Mouse, Order, Rect, calc};

const NOW: f64 = 1_800_000_000_000.0;

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }
}

fn desk(w: i32, h: i32, scale: f32) -> Desk {
    let mut d = Desk::new(w, h, scale, Order::Rgb, NOW);
    d.frame();
    d
}

fn click(d: &mut Desk, x: i32, y: i32) {
    d.mouse(Mouse::Move, x, y);
    d.mouse(Mouse::Down, x, y);
    d.mouse(Mouse::Up, x, y);
}

fn drag(d: &mut Desk, from: (i32, i32), to: (i32, i32)) {
    d.mouse(Mouse::Move, from.0, from.1);
    d.mouse(Mouse::Down, from.0, from.1);
    for i in 1..=8 {
        d.mouse(Mouse::Move, from.0 + (to.0 - from.0) * i / 8, from.1 + (to.1 - from.1) * i / 8);
    }
    d.mouse(Mouse::Up, to.0, to.1);
}

fn same(d: &mut Desk, what: &str) {
    let w = d.size().0;
    let whole = d.whole();
    if let Some(i) = whole.iter().zip(d.pixels()).position(|(a, b)| a != b) {
        panic!("{what}: pixel {},{} is {:06x} and should be {:06x}", i as i32 % w, i as i32 / w, d.pixels()[i], whole[i]);
    }
}

/// The promise of the whole project: after anything at all, the small drawings have left exactly
/// the picture that a full drawing makes. And nothing outside the reported places has changed.
fn anything(seed: u64, mut w: i32, mut h: i32, scale: f32, steps: usize) {
    let (mut r, mut now) = (Dice(seed * 7919 + 1), NOW);
    let mut d = desk(w, h, scale);
    for i in 0..4 {
        d.open(i);
    }
    for step in 0..steps {
        let mut did = String::new();
        for _ in 0..1 + r.below(4) {
            let (x, y) = (r.below(w + 40) - 20, r.below(h + 40) - 20);
            let kind = r.below(24);
            did += &format!("{kind}@{x},{y} ");
            match kind {
                0..=7 => d.mouse(Mouse::Move, x, y),
                8..=10 => d.mouse(Mouse::Down, x, y),
                11..=13 => d.mouse(Mouse::Up, x, y),
                14 => d.mouse(Mouse::Right, x, y),
                15 => d.double(x, y),
                16 => d.wheel(r.below(9) - 4),
                17 => d.text(["a", "wide words ", "7", "ñ", "+", "=", "\n"][r.below(7) as usize]),
                18 | 19 => {
                    use Key::*;
                    d.shift = r.below(3) == 0;
                    d.key([Left, Right, Up, Down, Home, End, PageUp, PageDown, Enter, Back, Delete, Escape, All, Copy, Cut, Next, Menu][r.below(17) as usize]);
                }
                20 => d.open(r.below(4) as usize),
                21 => d.leave(),
                22 => click(&mut d, x, h - 10),
                _ => {
                    now += f64::from(r.below(40_000));
                    d.tick(now);
                }
            }
        }
        if step % 40 == 39 {
            (w, h) = (1 + r.below(900), 1 + r.below(700));
            d.resize(w, h, [1.0, 1.25, scale][r.below(3) as usize]);
            d.frame();
            same(&mut d, &format!("seed {seed} step {step} (now {w}x{h})"));
        }
        let before = d.pixels().to_vec();
        let drawn = d.frame().to_vec();
        for (i, (a, b)) in before.iter().zip(d.pixels()).enumerate() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            assert!(a == b || drawn.iter().any(|r| r.has(x, y)), "seed {seed} step {step}: {x},{y} changed and was not reported ({did})");
        }
        same(&mut d, &format!("seed {seed} step {step} ({did})"));
    }
}

/// `SEEDS=100-140 cargo test` tries others.
fn seeds() -> std::ops::Range<u64> {
    let ends = std::env::var("SEEDS").ok().and_then(|s| s.split_once('-').and_then(|(a, b)| Some(a.parse().ok()?..b.parse().ok()?)));
    ends.unwrap_or(0..8)
}

#[test]
fn small_drawings_add_up_to_a_full_one() {
    std::thread::scope(|s| {
        for seed in seeds() {
            s.spawn(move || anything(seed, 640, 480, 1.0, 350));
        }
    });
}

#[test]
fn also_on_other_screens() {
    std::thread::scope(|s| {
        s.spawn(|| anything(100, 900, 620, 1.5, 150));
        s.spawn(|| anything(101, 375, 640, 1.0, 250));
        s.spawn(|| anything(102, 750, 1200, 2.0, 80));
        s.spawn(|| anything(103, 120, 90, 1.0, 400));
        s.spawn(|| anything(104, 1, 1, 1.0, 200));
    });
}

#[test]
fn nothing_happens_when_nothing_happens() {
    let mut d = desk(1280, 720, 1.0);
    d.open(0);
    d.open(3);
    d.frame();
    // The Cost window looks once more, a quarter of a second later.
    d.tick(NOW + 300.0);
    d.frame();
    for second in 1..60 {
        d.tick(NOW + f64::from(second) * 1000.0 - 1.0);
        assert_eq!(d.frame(), []);
    }
    assert!(d.wait() > 0.0 && d.wait() <= 1001.0);
    // A new minute: only the clock, and later the Cost window that reports it.
    d.tick(NOW + 60_000.0);
    let clock = d.frame()[0];
    assert!(clock.area() < 3000, "{clock:?}");
}

#[test]
fn moving_the_pointer_over_the_map_draws_nothing() {
    let mut d = desk(1280, 720, 1.0);
    for x in 200..1200 {
        d.mouse(Mouse::Move, x, 300);
        assert_eq!(d.frame(), []);
    }
}

#[test]
fn a_letter_draws_one_line() {
    let mut d = desk(1280, 720, 1.0);
    d.open(0);
    d.key(Key::All);
    d.text("One");
    d.frame();
    d.text("!");
    let drawn: Vec<Rect> = d.frame().to_vec();
    assert_eq!(drawn.len(), 1);
    assert!(drawn[0].h <= 24, "{drawn:?}");
    assert_eq!(d.note().as_deref(), Some("One!"));
    assert_eq!(d.note(), None);
}

#[test]
fn windows_fill_the_screen_and_come_back() {
    let mut d = desk(1280, 720, 1.0);
    d.open(1);
    // A new window is the first thing drawn.
    let first = d.frame()[0];
    let before = d.pixels().to_vec();
    let title = (first.x + 60, first.y + 12);
    d.double(title.0, title.1);
    d.frame();
    assert_ne!(before, d.pixels());
    d.double(title.0, title.1);
    d.frame();
    assert_eq!(before, d.pixels());
}

#[test]
fn letting_go_outside_the_screen_ends_the_drag() {
    let mut d = desk(1280, 720, 1.0);
    d.open(1);
    d.frame();
    let x = (0..1280).find(|&x| d.pixels()[(60 * 1280 + x) as usize] == 0x10233F).unwrap();
    let y = (0..720).find(|&y| d.pixels()[(y * 1280 + x + 100) as usize] == 0x10233F).unwrap();
    drag(&mut d, (x + 60, y + 14), (400, 5000));
    d.frame();
    d.mouse(Mouse::Move, 600, 300);
    d.mouse(Mouse::Move, 700, 200);
    assert_eq!(d.frame(), []);
    same(&mut d, "after the drag");
}

#[test]
fn sums() {
    for (sum, answer) in [("1+2×3", "7"), ("(1+2)×3", "9"), ("0.1+0.2", "0.3"), ("10÷4", "2.5"), ("2(3+4)", "14"), ("−3+1", "−2"), ("7−−2", "9"), ("8÷2÷2", "2"), ("1÷3", "0.33333333333"), ("99999999×99999999", "9.99999980e15"), ("(2+3", "5")] {
        assert_eq!(calc::show(calc::work_out(sum).unwrap()), answer, "{sum}");
    }
    for bad in ["1÷0", "1+", "", "1.2.3", ")", "×2"] {
        assert!(calc::work_out(bad).is_err(), "{bad}");
    }
}
