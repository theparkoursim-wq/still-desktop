//! What the shell costs on this computer. It only reads.

use std::{collections::BTreeMap, time::Duration};

use windows::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE},
    System::{
        Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

const PARTS: &[(&str, &str)] = &[
    ("explorer.exe", "bar, desktop and folders"),
    ("startmenuexperiencehost.exe", "start menu"),
    ("searchhost.exe", "search window"),
    ("shellexperiencehost.exe", "clock and quick settings"),
    ("widgets.exe", "widgets"),
    ("widgetservice.exe", "widgets"),
    ("still-shell.exe", "Still, with the process that guards the bar"),
];
const SECONDS: u64 = 20;

/// A program without a console can still write to the one it was started from.
pub fn console() {
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

struct Cost {
    count: u32,
    private: u64,
    /// In units of 100 nanoseconds.
    busy: u64,
}

/// Private memory in bytes, and processor time.
pub fn cost(p: HANDLE) -> Option<(u64, u64)> {
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        K32GetProcessMemoryInfo(p, (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), m.cb).ok().ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, kernel, user] = &mut t;
        GetProcessTimes(p, a, b, kernel, user).ok()?;
        let n = |t: &FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        Some((m.PrivateUsage as u64, n(kernel) + n(user)))
    }
}

fn look() -> BTreeMap<usize, Cost> {
    let mut all = BTreeMap::new();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return all;
        };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut e).is_ok();
        while more {
            let end = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&e.szExeFile[..end]).to_lowercase();
            if let Some(i) = PARTS.iter().position(|p| p.0 == name)
                && e.th32ProcessID != std::process::id()
                && let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID)
            {
                if let Some((private, busy)) = cost(p) {
                    let c = all.entry(i).or_insert(Cost { count: 0, private: 0, busy: 0 });
                    (c.count, c.private, c.busy) = (c.count + 1, c.private + private, c.busy + busy);
                }
                let _ = CloseHandle(p);
            }
            more = Process32NextW(list, &mut e).is_ok();
        }
        let _ = CloseHandle(list);
    }
    all
}

pub fn print() {
    console();
    println!("Measuring for {SECONDS} seconds. Don't touch anything, to see what it costs at rest.\n");
    let before = look();
    std::thread::sleep(Duration::from_secs(SECONDS));
    println!("{:<30}{:>4}{:>14}{:>12}", "", "", "private MB", "CPU ms");
    for (i, c) in look() {
        // One that started or ended meanwhile has no fair time.
        let busy = before.get(&i).filter(|b| b.count == c.count).and_then(|b| c.busy.checked_sub(b.busy));
        let busy = busy.map_or("?".into(), |b| (b / 10_000).to_string());
        println!("{:<30}{:>4}{:>14.1}{busy:>12}   {}", PARTS[i].0, format!("x{}", c.count), c.private as f64 / 1048576.0, PARTS[i].1);
    }
    println!("\nExplorer keeps running under Still, because it also has the desktop and the folders.\nSo Still adds its line to the total. It doesn't take Explorer's away.");
}
