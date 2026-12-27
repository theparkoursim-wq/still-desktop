//! Whatever happens to Still, the bar it stood in for comes back. These use a window of their own,
//! never the bar of Windows.

#![cfg(windows)]

use std::{
    process::{Child, Command},
    sync::Mutex,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::HiDpi::GetDpiForWindow,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowW, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, PostMessageW, SW_HIDE, SW_SHOWNA, ShowWindow, WM_CLOSE, WM_LBUTTONUP,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    },
    core::w,
};

const STILL: &str = env!("CARGO_BIN_EXE_still-shell");
/// Only one Still runs at a time.
static ONE: Mutex<()> = Mutex::new(());

struct Fake(HWND);
impl Fake {
    fn new() -> Self {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!("a bar"), WS_POPUP, 40, 640, 700, 48, None, None, None, None).unwrap();
            let _ = ShowWindow(h, SW_SHOWNA);
            Self(h)
        }
    }
    fn number(&self) -> String {
        (self.0.0 as isize).to_string()
    }
    /// Another process shows and hides this window, so it has to answer messages.
    fn becomes(&self, seen: bool) -> bool {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            let mut m = MSG::default();
            unsafe {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                if IsWindowVisible(self.0).as_bool() == seen {
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn still(over: &Fake) -> Child {
    Command::new(STILL).args(["--replace", &over.number()]).spawn().unwrap()
}

#[test]
fn it_comes_back_when_still_is_killed() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let bar = Fake::new();
    let mut s = still(&bar);
    let hid = bar.becomes(false);
    // The same as `taskkill /F`: Still can't do anything about it.
    s.kill().unwrap();
    s.wait().unwrap();
    assert!(hid, "it was never hidden");
    assert!(bar.becomes(true), "it didn't come back");
}

#[test]
fn it_comes_back_when_still_is_closed() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let bar = Fake::new();
    let mut s = still(&bar);
    let hid = bar.becomes(false);
    let still = unsafe { FindWindowW(w!("StillShell"), w!("Still bar")) };
    match still {
        Ok(h) => unsafe { PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default()).unwrap() },
        Err(_) => s.kill().unwrap(),
    }
    assert!(hid, "it was never hidden");
    assert!(bar.becomes(true), "it didn't come back");
    assert!(s.wait().unwrap().success());
}

#[test]
fn the_guard_waits_for_the_other_process() {
    let bar = Fake::new();
    let mut other = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    let mut guard = Command::new(STILL).args(["--guard", &other.id().to_string(), &bar.number()]).stdout(std::process::Stdio::null()).spawn().unwrap();
    let _ = unsafe { ShowWindow(bar.0, SW_HIDE) };
    std::thread::sleep(Duration::from_millis(500));
    assert!(!unsafe { IsWindowVisible(bar.0) }.as_bool(), "it was shown too early");
    other.kill().unwrap();
    other.wait().unwrap();
    assert!(bar.becomes(true));
    assert!(guard.wait().unwrap().success());
}

/// Opens the page and presses the first switch, off and on, then the button that undoes it all.
#[test]
fn the_switches_work_and_undo_puts_it_back() {
    use windows_registry::{CURRENT_USER, Type};
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let id = format!("StillTest-press-{}", std::process::id());
    let key = |k: &str| format!(r"Software\{id}\Software\Microsoft\Windows\CurrentVersion\{k}");
    CURRENT_USER.create(key("Run")).unwrap().set_string("A program", r"C:\Nowhere\a.exe").unwrap();
    let switches = CURRENT_USER.create(key(r"Explorer\StartupApproved\Run")).unwrap();
    let before = [2u8, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1];
    switches.set_bytes("A program", Type::Bytes, &before).unwrap();
    let now = || switches.get_value("A program").unwrap().to_vec();
    let becomes = |ok: &dyn Fn(&[u8]) -> bool| {
        (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(25));
            ok(&now())
        })
    };
    let bar = Fake::new();
    let mut s = Command::new(STILL).args(["--replace", &bar.number()]).env("STILL_TEST", &id).spawn().unwrap();
    let hid = bar.becomes(false);
    let click = |name, x: i32, y: i32| unsafe {
        let h = FindWindowW(w!("StillShell"), name).unwrap();
        let k = GetDpiForWindow(h) as i32;
        let (x, y) = (x * k / 96, y * k / 96);
        PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), LPARAM((y as isize) << 16 | x as isize)).unwrap();
        std::thread::sleep(Duration::from_millis(400));
    };
    let (_, page) = (click(w!("Still bar"), 20, 20), w!("Still"));
    let height = unsafe {
        let mut r = Default::default();
        let h = FindWindowW(w!("StillShell"), page).unwrap();
        windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r).unwrap();
        (r.bottom - r.top) * 96 / GetDpiForWindow(h) as i32
    };
    click(page, 230, height - 20);
    click(page, 340, 80);
    let off = becomes(&|v| v[0] == 3);
    click(page, 20, height - 20);
    let back = becomes(&|v| v == before);
    s.kill().unwrap();
    s.wait().unwrap();
    let returned = bar.becomes(true);
    CURRENT_USER.remove_tree(format!(r"Software\{id}")).unwrap();
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join(&id));
    assert!(hid && returned);
    assert!(off, "the switch did nothing");
    assert!(back, "undo didn't put it back");
}
