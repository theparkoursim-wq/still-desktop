//! The two windows: the bar and the panel. Everything here waits for a message. Nothing polls.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::mpsc::{Receiver, Sender},
};

use still_core::{
    Board, Rect,
    shell::{Bar, Choice, Item, Light, On, Pick, Start, View},
};
use windows::{
    Win32::{
        Foundation::*,
        Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS},
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            SystemInformation::GetLocalTime,
            Threading::CreateMutexW,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Controls::WM_MOUSELEAVE,
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::*,
            Shell::{ABM_NEW, ABM_REMOVE, ABN_FULLSCREENAPP, APPBARDATA, SHAppBarMessage},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PCWSTR, Result, w},
};

use crate::{
    guard::Hidden,
    look,
    programs::{self, Ask, Found, Program},
    startup,
    tasks::{Tasks, handle},
};

const FROM_SHELL: u32 = WM_APP + 1;
const CHANGED: u32 = WM_APP + 3;
const READ: usize = 1;
const MINUTE: usize = 2;
const BACK: usize = 3;
const NAME: PCWSTR = w!("StillShell");

/// What happened. While one thing is handled Windows can send more, and those wait here.
enum Event {
    Move(HWND, i32, i32),
    Leave(HWND),
    Click(HWND, i32, i32),
    Wheel(i32),
    Key(VIRTUAL_KEY),
    Letter(u16),
    Inactive,
    Toggle,
    Shell(usize, isize),
    Changed,
    Read,
    Minute,
    Back,
    Place,
    Colors,
    Fullscreen(bool),
    Explorer,
    Found,
}

struct Host {
    bar: Bar,
    start: Start,
    /// The page with the switches, while it is open, and what it shows.
    light: Option<(Light, Vec<startup::Program>)>,
    bar_window: HWND,
    start_window: HWND,
    tasks: Tasks,
    hidden: Option<Hidden>,
    /// Another window in the place of the system's bar, for the tests.
    other: Option<HWND>,
    away: bool,
    fullscreen: bool,
    pending: bool,
    programs: Vec<Program>,
    ask: Sender<Ask>,
    found: Receiver<Found>,
    asked: Vec<usize>,
    half: Option<u16>,
    scale: f32,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static WAITING: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

fn happened(e: Event) {
    WAITING.with_borrow_mut(|w| w.push_back(e));
    HOST.with(|h| {
        let Ok(mut h) = h.try_borrow_mut() else {
            return;
        };
        let Some(host) = h.as_mut() else { return };
        while let Some(e) = WAITING.with_borrow_mut(VecDeque::pop_front) {
            host.handle(e);
        }
        host.draw();
    });
}

fn is_night() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let _ = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    light == 0
}

fn screen_of(h: HWND) -> MONITORINFO {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m) };
    m
}

fn paint<K: Copy + PartialEq>(board: &Board<K>, dc: HDC, places: &[Rect]) {
    let (w, height) = board.size();
    for r in places {
        let rows = &board.pixels()[(r.y * w) as usize..(r.bottom() * w) as usize];
        // Only the rows of this place, so that the origin is always the first one.
        unsafe { SetDIBitsToDevice(dc, r.x, r.y, r.w as u32, r.h as u32, r.x, 0, 0, r.h as u32, rows.as_ptr().cast(), &look::sheet(w, r.h.min(height)), DIB_RGB_COLORS) };
    }
}

fn show_new<K: Copy + PartialEq>(h: HWND, board: &mut Board<K>) {
    let places = board.frame().to_vec();
    if !places.is_empty() {
        unsafe {
            let dc = GetDC(Some(h));
            paint(board, dc, &places);
            ReleaseDC(Some(h), dc);
        }
    }
}

impl Host {
    fn u(&self, points: i32) -> i32 {
        (points as f32 * self.scale).round() as i32
    }

    fn draw(&mut self) {
        show_new(self.bar_window, &mut self.bar.board);
        if self.bar.view().open {
            if let Some((l, _)) = &mut self.light {
                return show_new(self.start_window, &mut l.board);
            }
            show_new(self.start_window, &mut self.start.board);
            for i in self.start.bare() {
                if !self.asked.contains(&i) {
                    self.asked.push(i);
                    let _ = self.ask.send(Ask::Icon(i, self.programs[i].id.clone(), self.u(24)));
                }
            }
        }
    }

    fn handle(&mut self, e: Event) {
        match e {
            Event::Move(h, x, y) if h == self.bar_window => self.bar.over(Some((x, y))),
            Event::Move(_, x, y) if self.light.is_some() => self.light.as_mut().unwrap().0.over(Some((x, y))),
            Event::Move(_, x, y) => self.start.over(Some((x, y))),
            Event::Leave(h) if h == self.bar_window => self.bar.over(None),
            Event::Leave(_) => match &mut self.light {
                Some((l, _)) => l.over(None),
                None => self.start.over(None),
            },
            Event::Click(h, x, y) if h == self.bar_window => match self.bar.board.at(x, y) {
                Some(On::Start) => self.toggle(),
                Some(On::Task(id)) => self.go(id),
                Some(On::Tray) => self.step_aside(),
                Some(On::Clock) => programs::open("ms-settings:dateandtime"),
                Some(On::Battery) => programs::open("ms-settings:powersleep"),
                Some(On::Nothing) | None => {}
            },
            Event::Click(_, x, y) if self.light.is_some() => {
                let at = self.light.as_ref().and_then(|l| l.0.board.at(x, y));
                self.choose(at);
            }
            Event::Click(_, x, y) => match self.start.board.at(x, y) {
                Some(Pick::Light) => self.lighten(),
                Some(Pick::App(i)) => self.launch(Some(i)),
                Some(Pick::Swap) => {
                    self.close();
                    self.swap();
                }
                Some(Pick::Quit) => unsafe { PostQuitMessage(0) },
                Some(Pick::Find) | None => {}
            },
            Event::Wheel(lines) => match &mut self.light {
                Some((l, _)) => l.wheel(lines),
                None => self.start.wheel(lines),
            },
            Event::Key(VK_ESCAPE) if self.light.is_some() => self.choose(Some(Choice::Back)),
            Event::Key(_) | Event::Letter(_) if self.light.is_some() => {}
            Event::Key(k) => match k {
                VK_ESCAPE => self.close(),
                VK_RETURN => self.launch(self.start.chosen()),
                VK_UP => self.start.step(-1),
                VK_DOWN => self.start.step(1),
                VK_PRIOR => self.start.step(-8),
                VK_NEXT => self.start.step(8),
                VK_BACK => self.start.back(),
                _ => {}
            },
            Event::Letter(unit) => {
                let units: Vec<u16> = self.half.take().into_iter().chain([unit]).collect();
                match String::from_utf16(&units) {
                    Ok(text) => self.start.text(&text),
                    Err(_) if units.len() == 1 => self.half = Some(unit),
                    Err(_) => {}
                }
            }
            Event::Inactive => self.close(),
            Event::Toggle => self.toggle(),
            Event::Shell(what, id) => {
                let id = id as usize as u64;
                match what as u32 & 0x7FFF {
                    HSHELL_REDRAW if what as u32 & 0x8000 != 0 => self.tasks.calls(id),
                    HSHELL_REDRAW => self.tasks.changed(id, self.u(24)),
                    HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED | HSHELL_WINDOWREPLACED => {}
                    _ => return,
                }
                // Some programs change their title all the time. Four looks a second are enough.
                self.soon(if what as u32 == HSHELL_REDRAW { 250 } else { 40 });
            }
            Event::Changed => self.soon(40),
            Event::Read => {
                let _ = unsafe { KillTimer(Some(self.bar_window), READ) };
                self.pending = false;
                self.read();
            }
            Event::Minute => {
                self.read();
                self.wait_a_minute();
            }
            Event::Back => self.come_back(),
            Event::Place => self.place(),
            Event::Colors => self.place(),
            Event::Fullscreen(on) => {
                self.fullscreen = on;
                self.order();
            }
            Event::Explorer => {
                // Explorer started again, with a new bar.
                self.register();
                if let Some(h) = &self.hidden {
                    h.show(false);
                }
                self.place();
            }
            Event::Found => {
                while let Ok(f) = self.found.try_recv() {
                    match f {
                        Found::List(all) => {
                            self.programs = all;
                            self.asked.clear();
                            self.start.set_names(&self.programs.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
                        }
                        // The list may be another one by now.
                        Found::Icon(i, id, Some(p)) if self.programs.get(i).is_some_and(|p| p.id == id) => self.start.set_icon(i, Rc::new(p)),
                        Found::Icon(..) => {}
                    }
                }
            }
        }
    }

    fn soon(&mut self, ms: u32) {
        if !std::mem::replace(&mut self.pending, true) {
            unsafe { SetTimer(Some(self.bar_window), READ, ms, None) };
        }
    }

    fn read(&mut self) {
        let text = |f: &dyn Fn(&mut [u16]) -> i32| {
            let mut b = [0u16; 64];
            let n = f(&mut b).clamp(1, 64) as usize;
            // Windows puts narrow spaces and marks for the direction in some of them.
            String::from_utf16_lossy(&b[..n - 1]).replace(['\u{202F}', '\u{A0}'], " ").replace(['\u{200E}', '\u{200F}'], "")
        };
        let time = text(&|b| unsafe { GetTimeFormatEx(None, TIME_NOSECONDS, None, None, Some(b)) });
        let date = text(&|b| unsafe { GetDateFormatEx(None, DATE_SHORTDATE, None, None, Some(b), None) });
        let mut power = SYSTEM_POWER_STATUS::default();
        let known = unsafe { GetSystemPowerStatus(&mut power) }.is_ok() && power.BatteryLifePercent <= 100 && power.BatteryFlag & 128 == 0;
        let battery = known.then_some((power.BatteryLifePercent, power.ACLineStatus == 1));
        let tasks = self.tasks.read(self.u(24));
        self.bar.set(View { tasks, time, date, battery, open: self.bar.view().open, tray: self.hidden.is_some() });
    }

    fn wait_a_minute(&self) {
        let now = unsafe { GetLocalTime() };
        let left = 60_000 - u32::from(now.wSecond) * 1000 - u32::from(now.wMilliseconds).min(999);
        unsafe { SetTimer(Some(self.bar_window), MINUTE, left + 20, None) };
    }

    fn go(&mut self, id: u64) {
        let h = handle(id);
        unsafe {
            if self.bar.view().tasks.iter().any(|t| t.id == id && t.active) {
                let _ = ShowWindowAsync(h, SW_MINIMIZE);
            } else {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindowAsync(h, SW_RESTORE);
                }
                // A window with a question open can't come forward itself.
                let _ = SetForegroundWindow(GetLastActivePopup(h));
            }
        }
        self.soon(40);
    }

    fn toggle(&mut self) {
        if self.bar.view().open { self.close() } else { self.open() }
    }

    fn open(&mut self) {
        if self.away {
            return;
        }
        self.start.swap = if self.hidden.is_some() { "Give Windows its bar back" } else { "Use this as my taskbar" }.into();
        self.start.clear();
        self.bar.set(View { open: true, ..self.bar.view().clone() });
        let _ = self.ask.send(Ask::List);
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.bar_window, &mut r);
            let top = screen_of(self.bar_window).rcMonitor.top;
            let (w, h) = (self.u(380).min(r.right - r.left), self.u(544).min(r.top - top).max(1));
            self.start.resize(w, h, self.scale, is_night());
            self.start.board.frame();
            let _ = SetWindowPos(self.start_window, Some(HWND_TOPMOST), r.left, r.top - h, w, h, SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(self.start_window);
        }
    }

    fn close(&mut self) {
        if self.bar.view().open {
            self.light = None;
            self.bar.set(View { open: false, ..self.bar.view().clone() });
            let _ = unsafe { ShowWindow(self.start_window, SW_HIDE) };
        }
    }

    fn lighten(&mut self) {
        let (w, h) = self.start.board.size();
        self.light = Some((Light::new(w, h, self.scale, is_night(), Some(look::words)), startup::all()));
        self.choose(None);
    }

    /// A click on the page with the switches.
    fn choose(&mut self, what: Option<Choice>) {
        let Some((page, programs)) = &mut self.light else { return };
        match what {
            Some(Choice::Item(i)) => {
                if let Some(p) = programs.get_mut(i)
                    && startup::turn(p, !p.on)
                {
                    p.on = !p.on;
                }
            }
            Some(Choice::Undo) => {
                startup::undo_all();
                *programs = startup::all();
            }
            Some(Choice::Back) => {
                self.light = None;
                return self.start.redraw();
            }
            Some(Choice::Nothing) | None => {}
        }
        let items = programs.iter().map(|p| Item { name: p.name.clone(), on: p.on, using: p.using / 1_048_576, admin: p.everyone }).collect();
        page.set(items, startup::changed());
        if matches!(what, Some(Choice::Item(_) | Choice::Undo)) {
            // The question of Windows took the focus, which would close the panel.
            WAITING.with_borrow_mut(|w| w.retain(|e| !matches!(e, Event::Inactive)));
            let _ = unsafe { SetForegroundWindow(self.start_window) };
        }
    }

    fn launch(&mut self, i: Option<usize>) {
        if let Some(p) = i.and_then(|i| self.programs.get(i)) {
            let what = format!("shell:AppsFolder\\{}", p.id);
            self.close();
            programs::open(&what);
        }
    }

    /// From trying it to using it in place of the bar of Windows, and back.
    fn swap(&mut self) {
        if self.hidden.take().is_none() {
            self.hidden = Hidden::new(self.other);
        }
        self.place();
    }

    /// Lets the bar of Windows be seen, to use what is only there, such as the tray icons.
    fn step_aside(&mut self) {
        if let Some(h) = &self.hidden {
            h.show(true);
            self.away = true;
            self.close();
            self.order();
            unsafe { SetTimer(Some(self.bar_window), BACK, 6000, None) };
        }
    }

    fn come_back(&mut self) {
        let mut at = POINT::default();
        let mut bar = RECT::default();
        unsafe {
            let _ = GetCursorPos(&mut at);
            let _ = GetWindowRect(self.bar_window, &mut bar);
        }
        // Not while it is being used. A tray menu opens above the bar, so its surroundings count.
        if at.y >= bar.top - self.u(320) && at.x > (bar.left + bar.right) / 2 {
            return;
        }
        let _ = unsafe { KillTimer(Some(self.bar_window), BACK) };
        self.away = false;
        if let Some(h) = &self.hidden {
            h.show(false);
        }
        self.order();
    }

    fn order(&self) {
        let shown = !self.away && !self.fullscreen;
        unsafe {
            let _ = SetWindowPos(self.bar_window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if shown { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
        }
    }

    /// In place of the bar of Windows, or right above it. No other window has to move.
    fn place(&mut self) {
        self.scale = unsafe { GetDpiForWindow(self.bar_window) }.max(96) as f32 / 96.0;
        let m = screen_of(self.bar_window);
        let mut at = RECT { left: m.rcMonitor.left, right: m.rcMonitor.right, bottom: if self.hidden.is_some() { m.rcMonitor.bottom } else { m.rcWork.bottom }, top: 0 };
        at.top = at.bottom - self.u(48);
        if let Some(h) = self.other {
            let _ = unsafe { GetWindowRect(h, &mut at) };
        }
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        self.bar.resize(w, h, self.scale, is_night());
        self.tasks.forget_icons();
        self.read();
        self.close();
        let _ = unsafe { SetWindowPos(self.bar_window, Some(HWND_TOPMOST), at.left, at.top, w, h, SWP_NOACTIVATE) };
        self.order();
    }

    /// Asks Explorer to tell when a program fills the screen. This doesn't take space from anyone.
    fn register(&self) {
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.bar_window, uCallbackMessage: FROM_SHELL, ..Default::default() };
        unsafe { SHAppBarMessage(ABM_NEW, &mut a) };
    }
}

fn paint_all(h: HWND) -> bool {
    HOST.with(|host| {
        let Ok(host) = host.try_borrow() else {
            return false;
        };
        let Some(host) = host.as_ref() else {
            return false;
        };
        unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            if h == host.bar_window {
                let (w, t) = host.bar.board.size();
                paint(&host.bar.board, dc, &[Rect::new(0, 0, w, t)]);
            } else {
                let all = Rect::new(0, 0, host.start.board.size().0, host.start.board.size().1);
                match &host.light {
                    Some((l, _)) => paint(&l.board, dc, &[all]),
                    None => paint(&host.start.board, dc, &[all]),
                }
            }
            let _ = EndPaint(h, &p);
        }
        true
    })
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    let done = LRESULT(0);
    match m {
        WM_PAINT if paint_all(h) => return done,
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE if unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_NOACTIVATE.0 != 0 => {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            happened(Event::Move(h, at().0, at().1));
        }
        WM_MOUSELEAVE => happened(Event::Leave(h)),
        WM_LBUTTONUP => happened(Event::Click(h, at().0, at().1)),
        WM_MOUSEWHEEL => happened(Event::Wheel(-((wp.0 >> 16) as i16 as i32) / 40)),
        WM_KEYDOWN => happened(Event::Key(VIRTUAL_KEY(wp.0 as u16))),
        WM_CHAR => happened(Event::Letter(wp.0 as u16)),
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => happened(Event::Inactive),
        WM_HOTKEY => happened(Event::Toggle),
        WM_TIMER => match wp.0 {
            READ => happened(Event::Read),
            MINUTE => happened(Event::Minute),
            _ => happened(Event::Back),
        },
        WM_DISPLAYCHANGE | WM_DPICHANGED => happened(Event::Place),
        // SPI_SETWORKAREA, or another theme.
        WM_SETTINGCHANGE if wp.0 == 0x2F || wp.0 == 0 => happened(Event::Colors),
        WM_POWERBROADCAST | CHANGED => happened(Event::Changed),
        FROM_SHELL if wp.0 as u32 == ABN_FULLSCREENAPP => happened(Event::Fullscreen(lp.0 != 0)),
        programs::FOUND => happened(Event::Found),
        WM_CLOSE | WM_ENDSESSION => unsafe { PostQuitMessage(0) },
        _ => {
            let (shell, made) = NEWS.get();
            if m == shell && shell != 0 {
                happened(Event::Shell(wp.0, lp.0));
            } else if m == made && made != 0 {
                happened(Event::Explorer);
            } else {
                return unsafe { DefWindowProcW(h, m, wp, lp) };
            }
        }
    }
    done
}

thread_local! {
    /// The numbers of two messages that only have a name until Windows runs.
    static NEWS: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
    static TO: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
}

/// A window went to another desktop, or came from one.
unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == 0 && child == 0 && !h.is_invalid() && unsafe { GetAncestor(h, GA_ROOT) } == h {
        let _ = unsafe { PostMessageW(Some(TO.get()), CHANGED, WPARAM(0), LPARAM(0)) };
    }
}

pub fn run(replace: bool, other: Option<isize>) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _one = CreateMutexW(None, false, w!("Local\\StillShell"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let me = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: NAME, ..Default::default() };
        RegisterClassW(&class);
        let window = |style, title| CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | style, NAME, title, WS_POPUP, 0, 0, 1, 1, None, None, Some(me.into()), None);
        let bar_window = window(WS_EX_NOACTIVATE, w!("Still bar"))?;
        let start_window = window(WINDOW_EX_STYLE(0), w!("Still"))?;
        TO.set(bar_window);
        NEWS.set((RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated"))));

        let (ask, found) = programs::start(bar_window);
        let other = other.map(|h| HWND(h as *mut _));
        let host = Host {
            bar: Bar::new(1, 1, 1.0, false, Some(look::words)),
            start: Start::new(1, 1, 1.0, false, Some(look::words)),
            light: None,
            bar_window,
            start_window,
            tasks: Tasks::default(),
            hidden: if replace { Hidden::new(other) } else { None },
            other,
            away: false,
            fullscreen: false,
            pending: false,
            programs: Vec::new(),
            ask,
            found,
            asked: Vec::new(),
            half: None,
            scale: 1.0,
        };
        host.register();
        host.wait_a_minute();
        HOST.set(Some(host));
        happened(Event::Place);
        let _ = RegisterShellHookWindow(bar_window);
        let _ = RegisterHotKey(Some(bar_window), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(VK_SPACE.0));
        let hook = SetWinEventHook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, None, Some(moved), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0) == BOOL(1) {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let _ = UnhookWinEvent(hook);
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar_window, ..Default::default() };
        SHAppBarMessage(ABM_REMOVE, &mut a);
        // Shows the bar of Windows again, if it was hidden.
        drop(HOST.take());
        Ok(())
    }
}
