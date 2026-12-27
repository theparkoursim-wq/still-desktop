//! The programs of this computer: the same list as the start menu of Windows, read by a thread that
//! sleeps when nobody asks.

use std::sync::mpsc::{Receiver, Sender, channel};

use still_core::Picture;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, SIZE, WPARAM},
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree},
        UI::{
            Shell::{
                BHID_EnumItems, IEnumShellItems, IShellItem, IShellItemImageFactory,
                PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
                SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY, ShellExecuteW,
            },
            WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP},
        },
    },
    core::{HSTRING, Interface, w},
};

pub const FOUND: u32 = WM_APP + 2;

pub struct Program {
    pub name: String,
    pub id: String,
}

pub enum Ask {
    List,
    Icon(usize, String, i32),
}

pub enum Found {
    List(Vec<Program>),
    Icon(usize, String, Option<Picture>),
}

fn name(item: &IShellItem, how: SIGDN) -> Option<String> {
    unsafe {
        let text = item.GetDisplayName(how).ok()?;
        let s = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        s.filter(|s| !s.is_empty())
    }
}

fn list() -> windows::core::Result<Vec<Program>> {
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut all = Vec::new();
        loop {
            let mut one = [None];
            if items.Next(&mut one, None).is_err() {
                break;
            }
            let Some(item) = one[0].take() else { break };
            if let (Some(name), Some(id)) = (name(&item, SIGDN_NORMALDISPLAY), name(&item, SIGDN_PARENTRELATIVEPARSING)) {
                all.push(Program { name, id });
            }
        }
        Ok(all)
    }
}

fn icon(id: &str, side: i32) -> Option<Picture> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None).ok()?;
        let b = item.cast::<IShellItemImageFactory>().ok()?.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY).ok()?;
        crate::look::bitmap(b)
    }
}

/// Programs from the store don't give their windows an icon. The window says which program it is.
pub fn icon_of_window(h: HWND, side: i32) -> Option<Picture> {
    unsafe {
        let about: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let id = about.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
        if id.is_empty() { None } else { icon(&id, side) }
    }
}

pub fn open(what: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
}

/// Answers arrive in the channel, with a `FOUND` message to wake the window up.
pub fn start(to: HWND) -> (Sender<Ask>, Receiver<Found>) {
    let ((ask, asked), (tell, found)) = (channel(), channel());
    let to = to.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for a in asked {
            let answer = match a {
                Ask::List => Found::List(list().unwrap_or_default()),
                Ask::Icon(i, id, side) => {
                    let picture = icon(&id, side);
                    Found::Icon(i, id, picture)
                }
            };
            if tell.send(answer).is_err() {
                break;
            }
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), FOUND, WPARAM(0), LPARAM(0)) };
        }
    });
    (ask, found)
}
