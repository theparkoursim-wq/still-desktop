//! Which windows get a place on the bar, and their icons.

use std::{collections::HashMap, rc::Rc};

use still_core::{Picture, shell::Task};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, w},
};

use crate::{look, programs};

pub fn handle(id: u64) -> HWND {
    HWND(id as usize as *mut _)
}

pub fn title(h: HWND) -> String {
    let mut text = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut text) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}

/// The same rule as the bar of Windows: it can be seen, it isn't a helper and nothing owns it,
/// unless it asks for a place.
fn has_place(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let is = |s: WINDOW_EX_STYLE| style & s.0 != 0;
        if !is(WS_EX_APPWINDOW) && (is(WS_EX_TOOLWINDOW) || is(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Programs from the store leave hidden frames behind, and other desktops have windows too.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        cloaked == 0 && GetPropW(h, w!("ITaskList_Deleted")).is_invalid() && GetWindowTextLengthW(h) > 0
    }
}

pub fn list() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, to: LPARAM) -> BOOL {
        if has_place(h) {
            unsafe { (*(to.0 as *mut Vec<HWND>)).push(h) };
        }
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all
}

fn ask(h: HWND, which: u32) -> usize {
    let mut got = 0;
    unsafe { SendMessageTimeoutW(h, WM_GETICON, WPARAM(which as usize), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, Some(&mut got)) };
    got
}

#[derive(Default)]
pub struct Tasks {
    /// In the order they were first seen, so that nothing moves under the pointer.
    order: Vec<u64>,
    icons: HashMap<u64, (usize, Option<Rc<Picture>>)>,
    calls: Vec<u64>,
}

impl Tasks {
    pub fn calls(&mut self, id: u64) {
        if !self.calls.contains(&id) {
            self.calls.push(id);
        }
    }

    pub fn forget_icons(&mut self) {
        self.icons.clear();
    }

    /// The title or the icon of a window may be another one now.
    pub fn changed(&mut self, id: u64, side: i32) {
        if self.icons.contains_key(&id) {
            self.icon(id, side);
        }
    }

    fn icon(&mut self, id: u64, side: i32) -> Option<Rc<Picture>> {
        let h = handle(id);
        let from = [ask(h, if side > 20 { ICON_BIG } else { ICON_SMALL2 }), ask(h, ICON_SMALL2)].into_iter().find(|&i| i != 0);
        let from = from.unwrap_or_else(|| unsafe { GetClassLongPtrW(h, GCLP_HICON) });
        if let Some((old, picture)) = self.icons.get(&id)
            && *old == from
        {
            return picture.clone();
        }
        let picture = (from != 0).then(|| look::icon(HICON(from as *mut _), side)).flatten().or_else(|| programs::icon_of_window(h, side)).map(Rc::new);
        self.icons.insert(id, (from, picture.clone()));
        picture
    }

    pub fn read(&mut self, side: i32) -> Vec<Task> {
        let now: Vec<u64> = list().iter().map(|h| h.0 as usize as u64).collect();
        self.order.retain(|id| now.contains(id));
        // They come from the front to the back. The oldest are most often behind.
        self.order.extend(now.iter().rev().filter(|id| !self.order.contains(id)).copied().collect::<Vec<_>>());
        self.icons.retain(|id, _| now.contains(id));
        let front = unsafe { GetForegroundWindow() };
        let front = unsafe { GetAncestor(front, GA_ROOTOWNER) }.0 as usize as u64;
        self.calls.retain(|id| now.contains(id) && *id != front);
        self.order
            .clone()
            .into_iter()
            .map(|id| {
                let icon = match self.icons.get(&id) {
                    Some(i) => i.1.clone(),
                    None => self.icon(id, side),
                };
                Task { id, title: title(handle(id)), icon, active: id == front, calls: self.calls.contains(&id) }
            })
            .collect()
    }
}
