//! Still in a window of its own, on Windows, macOS and Linux.

#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use std::{
    num::NonZeroU32,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use softbuffer::{Context, Surface};
use still_core::{Cursor, Desk, Key, Mouse, Order};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WinKey, ModifiersState, NamedKey},
    window::{CursorIcon, Window, WindowId},
};

type Shared = Rc<Window>;

struct Shown {
    window: Shared,
    surface: Surface<Shared, Shared>,
    desk: Desk,
}

struct Host {
    shown: Option<Shown>,
    offset: i32,
    mods: ModifiersState,
    at: (i32, i32),
    click: Option<(Instant, (i32, i32))>,
    clipboard: Option<arboard::Clipboard>,
    note: Option<String>,
    failed: Option<String>,
}

/// The one file it writes: what is in Notes.
fn note_path() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) { var("APPDATA") } else { var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))) };
    Some(base?.join("still-desktop").join("note.txt"))
}

impl Host {
    fn now(&self) -> f64 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0 + f64::from(self.offset) * 1000.0
    }

    fn save(&mut self) {
        if let (Some(text), Some(path)) = (self.note.take(), note_path()) {
            let write = || std::fs::create_dir_all(path.parent()?).and_then(|()| std::fs::write(&path, &text)).ok();
            if write().is_none() {
                self.note = Some(text);
            }
        }
    }

    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn std::error::Error>> {
        let look = Window::default_attributes().with_title("Still").with_inner_size(LogicalSize::new(1180, 740));
        let window = Rc::new(events.create_window(look)?);
        let surface = Surface::new(&Context::new(window.clone())?, window.clone())?;
        let size = window.inner_size();
        let mut desk = Desk::new(size.width as i32, size.height as i32, window.scale_factor() as f32, Order::Rgb, self.now());
        if let Some(text) = note_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            desk.set_note(&text.replace("\r\n", "\n"));
        }
        window.set_ime_allowed(true);
        desk.open(0);
        self.shown = Some(Shown { window, surface, desk });
        Ok(())
    }

    /// Draws what changed, if anything did, and sleeps until the next event or minute.
    fn settle(&mut self, events: &ActiveEventLoop) {
        let now = self.now();
        let Some(s) = &mut self.shown else { return };
        s.desk.tick(now);
        if let Err(e) = s.show(false) {
            self.failed = Some(e.to_string());
            events.exit();
        }
        if let Some(text) = s.desk.copied.take()
            && let Some(c) = &mut self.clipboard
        {
            let _ = c.set_text(text);
        }
        s.window.set_cursor(match s.desk.cursor() {
            Cursor::Arrow => CursorIcon::Default,
            Cursor::Text => CursorIcon::Text,
            Cursor::Across => CursorIcon::EwResize,
            Cursor::Down => CursorIcon::NsResize,
            Cursor::Falling => CursorIcon::NwseResize,
            Cursor::Rising => CursorIcon::NeswResize,
        });
        if let Some(text) = s.desk.note() {
            self.note = Some(text);
        }
        events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(s.desk.wait() / 1000.0 + 0.002)));
    }
}

impl Shown {
    fn show(&mut self, all: bool) -> Result<(), softbuffer::SoftBufferError> {
        let (w, h) = self.desk.size();
        let size = self.window.inner_size();
        let (Some(nw), Some(nh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        if (size.width as i32, size.height as i32) != (w, h) {
            return Ok(());
        }
        let drawn = self.desk.frame().to_vec();
        if drawn.is_empty() && !all {
            return Ok(());
        }
        self.surface.resize(nw, nh)?;
        let mut buffer = self.surface.buffer_mut()?;
        // An older buffer has missed some drawings, so it gets the whole picture.
        if all || buffer.age() != 1 {
            buffer.copy_from_slice(self.desk.pixels());
            return buffer.present();
        }
        let part = |n: i32| NonZeroU32::new(n as u32).unwrap_or(NonZeroU32::MIN);
        let mut places = Vec::with_capacity(drawn.len());
        for r in drawn {
            for y in r.y..r.bottom() {
                let at = (y * w + r.x) as usize;
                let to = at + r.w as usize;
                buffer[at..to].copy_from_slice(&self.desk.pixels()[at..to]);
            }
            places.push(softbuffer::Rect { x: r.x as u32, y: r.y as u32, width: part(r.w), height: part(r.h) });
        }
        buffer.present_with_damage(&places)
    }
}

impl ApplicationHandler for Host {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.shown.is_none()
            && let Err(e) = self.open(events)
        {
            self.failed = Some(e.to_string());
            events.exit();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(s) = &mut self.shown else { return };
        let d = &mut s.desk;
        match event {
            WindowEvent::CloseRequested => {
                self.save();
                events.exit();
            }
            WindowEvent::Focused(false) => self.save(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = s.show(true) {
                    self.failed = Some(e.to_string());
                    events.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                let size = s.window.inner_size();
                // A hidden window has no size. Keep the desktop as it is until it comes back.
                if size.width > 0 && size.height > 0 {
                    d.resize(size.width as i32, size.height as i32, s.window.scale_factor() as f32);
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.mods = m.state();
                d.shift = self.mods.shift_key();
            }
            WindowEvent::CursorMoved { position: p, .. } => {
                self.at = (p.x as i32, p.y as i32);
                d.mouse(Mouse::Move, self.at.0, self.at.1);
            }
            WindowEvent::CursorLeft { .. } => d.leave(),
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.at;
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        d.mouse(Mouse::Down, x, y);
                        let near = |p: (i32, i32)| (p.0 - x).abs().max((p.1 - y).abs()) < 6;
                        if self.click.take_if(|c| c.0.elapsed() < Duration::from_millis(400) && near(c.1)).is_some() {
                            d.double(x, y);
                        } else {
                            self.click = Some((Instant::now(), (x, y)));
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => d.mouse(Mouse::Up, x, y),
                    (MouseButton::Right, ElementState::Pressed) => d.mouse(Mouse::Right, x, y),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => d.wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => (-y * 3.0).round() as i32,
                MouseScrollDelta::PixelDelta(p) => (-p.y / 24.0).round() as i32,
            }),
            WindowEvent::Ime(Ime::Commit(text)) => d.text(&text),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let command = if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() };
                let named = match &event.logical_key {
                    WinKey::Named(n) => match n {
                        NamedKey::Space if command => Some(Key::Menu),
                        NamedKey::Tab => Some(Key::Next),
                        NamedKey::ArrowLeft => Some(Key::Left),
                        NamedKey::ArrowRight => Some(Key::Right),
                        NamedKey::ArrowUp => Some(Key::Up),
                        NamedKey::ArrowDown => Some(Key::Down),
                        NamedKey::Home => Some(Key::Home),
                        NamedKey::End => Some(Key::End),
                        NamedKey::PageUp => Some(Key::PageUp),
                        NamedKey::PageDown => Some(Key::PageDown),
                        NamedKey::Enter => Some(Key::Enter),
                        NamedKey::Backspace => Some(Key::Back),
                        NamedKey::Delete => Some(Key::Delete),
                        NamedKey::Escape => Some(Key::Escape),
                        _ => None,
                    },
                    // AltGr counts as control and alt together, and writes a letter.
                    WinKey::Character(c) if command && !self.mods.alt_key() => match c.to_lowercase().as_str() {
                        "a" => Some(Key::All),
                        "c" => Some(Key::Copy),
                        "x" => Some(Key::Cut),
                        "v" => {
                            if let Some(text) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) {
                                d.text(&text.replace("\r\n", "\n"));
                            }
                            return;
                        }
                        _ => return,
                    },
                    _ => None,
                };
                match (named, event.text) {
                    (Some(k), _) => d.key(k),
                    (None, Some(text)) => d.text(&text),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.settle(events);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let offset = time::UtcOffset::current_local_offset().map_or(0, time::UtcOffset::whole_seconds);
    let mut host = Host { shown: None, offset, mods: ModifiersState::empty(), at: (0, 0), click: None, clipboard: arboard::Clipboard::new().ok(), note: None, failed: None };
    EventLoop::new()?.run_app(&mut host)?;
    host.failed.map_or(Ok(()), |e| Err(e.into()))
}
