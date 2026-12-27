//! The functions that `docs/index.html` calls. Numbers go in and out; text goes through one buffer.

use std::cell::RefCell;

use still_core::{Cursor, Desk, Key, Mouse, Order};

struct Page {
    desk: Desk,
    rects: Vec<i32>,
    text: Vec<u8>,
}

thread_local!(static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) });

fn page<T: Default>(act: impl FnOnce(&mut Page) -> T) -> T {
    PAGE.with_borrow_mut(|p| p.as_mut().map(act).unwrap_or_default())
}

#[unsafe(no_mangle)]
pub extern "C" fn start(w: i32, h: i32, scale: f32, now: f64) {
    PAGE.set(Some(Page { desk: Desk::new(w, h, scale, Order::Rgba, now), rects: Vec::new(), text: Vec::new() }));
}

#[unsafe(no_mangle)]
pub extern "C" fn resize(w: i32, h: i32, scale: f32) {
    page(|p| p.desk.resize(w, h, scale));
}

/// Draws what changed and returns how many rectangles that is.
#[unsafe(no_mangle)]
pub extern "C" fn frame(now: f64) -> usize {
    page(|p| {
        p.desk.tick(now);
        p.rects = p.desk.frame().iter().flat_map(|r| [r.x, r.y, r.w, r.h]).collect();
        p.rects.len() / 4
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rects() -> usize {
    page(|p| p.rects.as_ptr() as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn pixels() -> usize {
    page(|p| p.desk.pixels().as_ptr() as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn next_wake() -> f64 {
    page(|p| p.desk.wait())
}

#[unsafe(no_mangle)]
pub extern "C" fn open_app(app: usize) {
    if app < 4 {
        page(|p| p.desk.open(app));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mouse(kind: u32, x: i32, y: i32) {
    page(|p| match kind {
        0 => p.desk.mouse(Mouse::Move, x, y),
        1 => p.desk.mouse(Mouse::Down, x, y),
        2 => p.desk.mouse(Mouse::Up, x, y),
        3 => p.desk.mouse(Mouse::Right, x, y),
        4 => p.desk.double(x, y),
        _ => p.desk.leave(),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn wheel(lines: i32) {
    page(|p| p.desk.wheel(lines));
}

#[unsafe(no_mangle)]
pub extern "C" fn cursor() -> usize {
    page(|p| match p.desk.cursor() {
        Cursor::Arrow => 0,
        Cursor::Text => 1,
        Cursor::Across => 2,
        Cursor::Down => 3,
        Cursor::Falling => 4,
        Cursor::Rising => 5,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn key(key: usize, shift: bool) {
    use Key::*;
    const KEYS: [Key; 17] = [Left, Right, Up, Down, Home, End, PageUp, PageDown, Enter, Back, Delete, Escape, All, Copy, Cut, Next, Menu];
    page(|p| {
        p.desk.shift = shift;
        if let Some(&k) = KEYS.get(key) {
            p.desk.key(k);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn shift(on: bool) {
    page(|p| p.desk.shift = on);
}

/// Makes room for `len` bytes of text that the page is about to write.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> usize {
    page(|p| {
        p.text = vec![0; len];
        p.text.as_ptr() as usize
    })
}

/// Uses the text in the buffer: 0 types it, 1 puts it in Notes.
#[unsafe(no_mangle)]
pub extern "C" fn text(kind: u32) {
    page(|p| {
        let text = String::from_utf8_lossy(&p.text).into_owned();
        if kind == 0 { p.desk.text(&text) } else { p.desk.set_note(&text) }
    });
}

/// Fills the buffer with 0 what was copied or 1 the changed note, and returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn take(kind: u32) -> usize {
    page(|p| {
        let new = if kind == 0 { p.desk.copied.take() } else { p.desk.note() };
        p.text = new.unwrap_or_default().into_bytes();
        p.text.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn words() -> usize {
    page(|p| p.text.as_ptr() as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn night(on: bool) {
    page(|p| p.desk.set_night(on));
}
