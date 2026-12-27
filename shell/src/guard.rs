//! Hiding the bar of Windows, and making sure that it comes back.
//!
//! Hiding is only `ShowWindow` on a window of Explorer. No setting changes, so signing out or
//! restarting Explorer also undoes it. A second process waits for Still to end, however it ends,
//! and shows the bar again. It is ready before the bar is hidden.

use std::{
    io::Read,
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        UI::WindowsAndMessaging::{FindWindowW, IsWindow, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow},
    },
    core::w,
};

pub fn system_bar() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok().filter(|h| !h.is_invalid())
}

fn show(h: HWND, on: bool) {
    unsafe {
        if IsWindow(Some(h)).as_bool() && IsWindowVisible(h).as_bool() != on {
            let _ = ShowWindow(h, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

/// The bar of Windows while Still stands in for it.
pub struct Hidden {
    /// Another window than the real bar, for the tests.
    other: Option<HWND>,
    watcher: Child,
}

impl Hidden {
    /// `None` if there is nothing to hide, or nobody to bring it back.
    pub fn new(other: Option<HWND>) -> Option<Self> {
        let bar = other.or_else(system_bar)?;
        let mut watcher = Command::new(std::env::current_exe().ok()?)
            .args(["--guard", &std::process::id().to_string(), &other.map_or(0, |h| h.0 as isize).to_string()])
            .stdout(Stdio::piped())
            .creation_flags(0x0800_0000)
            .spawn()
            .ok()?;
        // It writes one byte when it is waiting for this process.
        if watcher.stdout.take()?.read_exact(&mut [0]).is_err() {
            let _ = watcher.kill();
            return None;
        }
        show(bar, false);
        Some(Self { other, watcher })
    }

    pub fn bar(&self) -> Option<HWND> {
        self.other.or_else(system_bar)
    }

    pub fn show(&self, on: bool) {
        if let Some(h) = self.bar() {
            show(h, on);
        }
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        self.show(true);
        let _ = self.watcher.kill();
        let _ = self.watcher.wait();
    }
}

/// The second process. `other` is 0 for the bar of Windows.
pub fn watch(process: u32, other: isize) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) else {
            return;
        };
        use std::io::Write;
        let mut out = std::io::stdout();
        if out.write_all(b".").and_then(|()| out.flush()).is_ok() {
            WaitForSingleObject(p, INFINITE);
            match other {
                0 => restore(),
                h => show(HWND(h as *mut _), true),
            }
        }
        let _ = CloseHandle(p);
    }
}

pub fn restore() {
    if let Some(h) = system_bar() {
        show(h, true);
    }
}
