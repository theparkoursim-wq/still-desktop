//! Draws the moving picture of the README: raw frames of 1280 by 640, `bgr0`, to standard output.

use std::io::{Result, Write};

use still_core::{
    Desk, Order,
    shell::{Bar, On, Pick, Start, Task, View},
};

const W: i32 = 1280;
const H: i32 = 640;
const BAR: i32 = 48;
const PANEL: (i32, i32) = (380, 504);

/// The weather map, without the icons on its left and the bar below.
fn sky() -> Vec<u32> {
    let mut d = Desk::new(W + 120, H, 1.0, Order::Rgb, 1_798_281_600_000.0);
    d.frame();
    d.pixels().chunks((W + 120) as usize).flat_map(|row| row[120..].to_vec()).collect()
}

fn frames(sky: &[u32], bar: &mut Bar, start: &mut Start, many: usize) -> Result<()> {
    bar.board.frame();
    start.board.frame();
    let mut all = sky.to_vec();
    let mut put = |pixels: &[u32], w: i32, top: i32| {
        for (y, row) in pixels.chunks(w as usize).enumerate() {
            let at = (top as usize + y) * W as usize;
            all[at..at + row.len()].copy_from_slice(row);
        }
    };
    put(bar.board.pixels(), W, H - BAR);
    if bar.view().open {
        put(start.board.pixels(), PANEL.0, H - BAR - PANEL.1);
    }
    let bytes: Vec<u8> = all.iter().flat_map(|p| p.to_le_bytes()).collect();
    (0..many).try_for_each(|_| std::io::stdout().write_all(&bytes))
}

fn main() -> Result<()> {
    let sky = sky();
    let task = |id, title: &str| Task { id, title: title.into(), ..Task::default() };
    let mut bar = Bar::new(W, BAR, 1.0, false, None);
    let mut start = Start::new(PANEL.0, PANEL.1, 1.0, false, None);
    start.swap = "Use this as my taskbar".into();
    start.set_names(&["Calculator", "Calendar", "Camera", "Clock", "Files", "Mail", "Maps", "Music", "Notepad", "Paint", "Photos", "Settings", "Terminal", "Weather"].map(String::from));
    let mut v = View { tasks: vec![task(1, "Budget 2027"), task(2, "Mail"), task(3, "Photos")], time: "10:41".into(), date: "26/12/2026".into(), battery: Some((80, false)), ..View::default() };
    v.tasks[0].active = true;
    bar.set(v.clone());
    frames(&sky, &mut bar, &mut start, 12)?;
    // Another window calls, and is answered.
    v.tasks[1].calls = true;
    bar.set(v.clone());
    frames(&sky, &mut bar, &mut start, 10)?;
    let at = (0..W).find(|&x| bar.board.at(x, 20) == Some(On::Task(2))).unwrap_or(0) + 60;
    bar.over(Some((at, 20)));
    frames(&sky, &mut bar, &mut start, 5)?;
    (v.tasks[0].active, v.tasks[1].active, v.tasks[1].calls) = (false, true, false);
    bar.set(v.clone());
    frames(&sky, &mut bar, &mut start, 10)?;
    bar.over(None);
    v.open = true;
    bar.set(v.clone());
    frames(&sky, &mut bar, &mut start, 12)?;
    for c in ["m", "u", "s"] {
        start.text(c);
        frames(&sky, &mut bar, &mut start, 5)?;
    }
    assert!((0..PANEL.1).any(|y| matches!(start.board.at(60, y), Some(Pick::App(7)))));
    frames(&sky, &mut bar, &mut start, 8)?;
    v.open = false;
    v.tasks[1].active = false;
    v.tasks.push(Task { active: true, ..task(4, "Music") });
    v.time = "10:42".into();
    bar.set(v);
    frames(&sky, &mut bar, &mut start, 20)
}
