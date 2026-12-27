//! What an app is to the desktop.

use crate::{
    font::Fonts,
    paint::Canvas,
    rect::{Dirty, Rect},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Back,
    Delete,
    Escape,
    All,
    Copy,
    Cut,
    /// Go to the next window.
    Next,
    /// Open or close the menu.
    Menu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    Drag,
    Up,
    Right,
}

/// What an app may use while it handles an event. It marks what it changed in `dirty`; the rest of
/// its window stays on the screen as it is.
pub struct Ctx<'a> {
    pub area: Rect,
    pub dirty: &'a mut Dirty,
    pub fonts: &'a Fonts,
    pub scale: f32,
    pub copied: &'a mut Option<String>,
    pub shift: bool,
    pub seed: u64,
}

impl Ctx<'_> {
    pub fn u(&self, points: i32) -> i32 {
        (points as f32 * self.scale).round() as i32
    }
}

pub trait App {
    fn name(&self) -> &'static str;
    /// Its size when it first opens and the smallest one, in points.
    fn size(&self) -> (i32, i32);
    fn least(&self) -> (i32, i32);
    /// Lines on a 24-point square.
    fn icon(&self) -> &'static [(f32, f32, f32, f32)];
    fn paint(&self, c: &mut Canvas, area: Rect, focus: bool);
    /// Its window has a new size. All of it will be drawn again.
    fn resized(&mut self, _: &mut Ctx) {}
    fn touch(&mut self, _: &mut Ctx, _: Touch, _x: i32, _y: i32) {}
    fn wheel(&mut self, _: &mut Ctx, _lines: i32) {}
    fn key(&mut self, _: &mut Ctx, _: Key) {}
    fn text(&mut self, _: &mut Ctx, _: &str) {}
    fn is_text(&self) -> bool {
        false
    }
}
