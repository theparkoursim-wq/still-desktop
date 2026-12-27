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
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowW, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, PostMessageW, SW_HIDE, SW_SHOWNA, ShowWindow, WM_CLOSE, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_POPUP,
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
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!("a bar"), WS_POPUP, 40, 40, 700, 48, None, None, None, None).unwrap();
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
