//! Prints what common things cost: `cargo run --release -p still-core --example cost`

use std::time::Instant;

use still_core::{Desk, Key, Mouse, Order};

fn main() {
    let (w, h) = (1920, 1080);
    let now = 1_800_000_000_000.0;
    let mut d = Desk::new(w, h, 1.0, Order::Rgb, now);
    let screen = (w * h) as f32;
    let say = |what: &str, times: usize, d: &mut Desk, act: &mut dyn FnMut(&mut Desk, usize)| {
        let (mut pixels, start) = (0u64, Instant::now());
        for i in 0..times {
            act(d, i);
            pixels += d.frame().iter().map(|r| r.area()).sum::<u64>();
        }
        let each = pixels as f32 / times as f32;
        println!("{what:<34}{each:>12.0} pixels {:>7.2}% of the screen {:>8.1} us", 100.0 * each / screen, start.elapsed().as_micros() as f32 / times as f32);
    };
    say("the first picture", 1, &mut d, &mut |_, _| {});
    d.open(0);
    let r = d.frame()[0];
    d.key(Key::All);
    d.text("x");
    d.frame();
    say("one letter in Notes", 40, &mut d, &mut |d, _| d.text("a"));
    let (x, y) = (r.x + 80, r.y + 12);
    d.mouse(Mouse::Down, x, y);
    say("moving a window by 8 pixels", 60, &mut d, &mut |d, i| d.mouse(Mouse::Move, x + 8 * (i as i32 + 1), y + 60));
    d.mouse(Mouse::Up, x + 480, y + 60);
    d.frame();
    say("the pointer over the wallpaper", 200, &mut d, &mut |d, i| d.mouse(Mouse::Move, 300 + i as i32, 900));
    say("a new minute", 10, &mut d, &mut |d, i| d.tick(now + 60_000.0 * (i + 1) as f64));
    say("nothing", 1000, &mut d, &mut |_, _| {});
}
