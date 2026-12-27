//! What starts with Windows for this user, what it is using now, and turning it off and on.
//!
//! It is the same switch as in the Task Manager: a value next to the list, not the list itself, so
//! nothing is deleted. What was there before is written to a file first, and `undo` puts it back.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, MAX_PATH},
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ},
            Environment::ExpandEnvironmentStringsW,
            ProcessStatus::K32EnumProcesses,
            Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{HSTRING, Interface, PWSTR},
};
use windows_registry::{CURRENT_USER, Type};

const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const SWITCHES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

pub struct Program {
    /// `Run` for the list in the registry, `StartupFolder` for the folder.
    place: &'static str,
    id: String,
    pub name: String,
    pub on: bool,
    /// Private memory of what runs from its folder now, in bytes.
    pub using: u64,
}

struct Change {
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

pub struct Startup {
    /// Where the lists are. The tests use a place of their own.
    root: String,
    folder: Option<PathBuf>,
    saved: PathBuf,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// Odd is off. Nothing written is on.
fn is_on(value: Option<&[u8]>) -> bool {
    value.and_then(<[u8]>::first).is_none_or(|b| b & 1 == 0)
}

fn switch(on: bool) -> Vec<u8> {
    let mut v = vec![0; 12];
    v[0] = if on { 2 } else { 3 };
    if !on {
        // Since when, in the clock of Windows.
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 / 100 + 116_444_736_000_000_000;
        v[4..].copy_from_slice(&since.to_le_bytes());
    }
    v
}

/// The program at the start of a command.
pub fn program_of(command: &str) -> Option<PathBuf> {
    let c = command.trim();
    let path = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        // Without quotes a path can still have spaces.
        None => c.to_ascii_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]),
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// `electron.app.Loom` is Loom. Some programs sign the list with a number.
pub fn friendly(id: &str, program: Option<&Path>) -> String {
    let mut name = id.strip_prefix("electron.app.").unwrap_or(id);
    for end in ["AutoLaunch_", "RunOnStartup", "TaskUser"] {
        name = name.split(end).next().filter(|n| !n.is_empty()).unwrap_or(name);
    }
    match program.and_then(Path::file_stem) {
        Some(stem) if name.contains(['\\', '{']) => stem.to_string_lossy().into_owned(),
        _ => name.trim().into(),
    }
}

fn expanded(text: &str) -> String {
    let mut out = [0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(text), Some(&mut out)) } as usize;
    if (1..=out.len()).contains(&n) { String::from_utf16_lossy(&out[..n - 1]) } else { text.into() }
}

fn target(link: &Path) -> Option<PathBuf> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link), STGM_READ).ok()?;
        let mut path = [0u16; MAX_PATH as usize];
        l.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        let end = path.iter().position(|&c| c == 0)?;
        (end > 0).then(|| PathBuf::from(String::from_utf16_lossy(&path[..end])))
    }
}

/// If what runs at `path` belongs to the program: the same folder or one inside. Programs of
/// Windows itself share theirs, so there only the same file counts.
pub fn belongs(path: &str, program: &Path, windows: &str) -> bool {
    let (path, program, windows) = (path.to_lowercase(), program.to_string_lossy().to_lowercase(), windows.to_lowercase());
    if path == program {
        return true;
    }
    let Some((folder, _)) = program.rsplit_once('\\') else { return false };
    let shared = folder.starts_with(&windows) || folder.matches('\\').count() < 2;
    !shared && path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('\\'))
}

/// Every process that lets itself be asked, and its private memory.
fn running() -> Vec<(String, u64)> {
    let (mut ids, mut size) = (vec![0u32; 4096], 0);
    let mut all = Vec::new();
    unsafe {
        if !K32EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut size).as_bool() {
            return all;
        }
        for &id in &ids[..size as usize / 4] {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { continue };
            let (mut path, mut n) = ([0u16; 1024], 1024);
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n).is_ok()
                && let Some((private, _)) = crate::measure::cost(p)
            {
                all.push((String::from_utf16_lossy(&path[..n as usize]), private));
            }
            let _ = CloseHandle(p);
        }
    }
    all
}

impl Startup {
    pub fn new() -> Option<Self> {
        // The tests press the switches of a list of their own.
        if let Ok(id) = std::env::var("STILL_TEST") {
            return Some(Self { root: format!(r"Software\{id}\"), folder: None, saved: std::env::temp_dir().join(id).join("startup.txt") });
        }
        let data = PathBuf::from(std::env::var_os("APPDATA")?);
        Some(Self { root: String::new(), folder: Some(data.join(r"Microsoft\Windows\Start Menu\Programs\Startup")), saved: data.join(r"still-desktop\startup.txt") })
    }

    fn value(&self, place: &str, id: &str) -> Option<Vec<u8>> {
        CURRENT_USER.open(format!(r"{}{SWITCHES}\{place}", self.root)).ok()?.get_value(id).ok().map(|v| v.to_vec())
    }

    fn write(&self, place: &str, id: &str, value: Option<&[u8]>) -> bool {
        let Ok(k) = CURRENT_USER.create(format!(r"{}{SWITCHES}\{place}", self.root)) else { return false };
        match value {
            Some(v) => k.set_bytes(id, Type::Bytes, v).is_ok(),
            None => k.remove_value(id).is_ok() || self.value(place, id).is_none(),
        }
    }

    pub fn read(&self) -> Vec<Program> {
        let mut found: Vec<(&'static str, String, String, Option<PathBuf>)> = Vec::new();
        if let Ok(k) = CURRENT_USER.open(format!("{}{LIST}", self.root)) {
            let names: Vec<String> = k.values().map(|v| v.map(|v| v.0).collect()).unwrap_or_default();
            for id in names.into_iter().filter(|n| !n.is_empty()) {
                let program = k.get_string(&id).ok().and_then(|c| program_of(&expanded(&c)));
                let name = friendly(&id, program.as_deref());
                found.push(("Run", id, name, program));
            }
        }
        for f in self.folder.iter().filter_map(|f| fs::read_dir(f).ok()).flatten().flatten() {
            let (path, id) = (f.path(), f.file_name().to_string_lossy().into_owned());
            if id.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let is_link = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            found.push(("StartupFolder", id, name, if is_link { target(&path) } else { Some(path) }));
        }
        let (now, windows) = (running(), std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
        let mut all: Vec<Program> = found
            .into_iter()
            .map(|(place, id, name, program)| {
                let using = program.map_or(0, |p| now.iter().filter(|r| belongs(&r.0, &p, &windows)).map(|r| r.1).sum());
                Program { on: is_on(self.value(place, &id).as_deref()), place, id, name, using }
            })
            .collect();
        // What weighs and is on comes first.
        all.sort_by_key(|p| (!p.on, std::cmp::Reverse(p.using), p.name.to_lowercase()));
        all
    }

    fn changes(&self) -> BTreeMap<(String, String), Change> {
        let line = |l: &str| {
            let mut parts = l.split('\t');
            let (place, id, before, after) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            let before = if before == "-" { None } else { Some(unhex(before)?) };
            Some(((place.into(), id.into()), Change { before, after: unhex(after)? }))
        };
        fs::read_to_string(&self.saved).unwrap_or_default().lines().filter_map(line).collect()
    }

    fn save(&self, changes: &BTreeMap<(String, String), Change>) -> std::io::Result<()> {
        if changes.is_empty() {
            return if self.saved.exists() { fs::remove_file(&self.saved) } else { Ok(()) };
        }
        let text: String = changes.iter().map(|((place, id), c)| format!("{place}\t{id}\t{}\t{}\n", c.before.as_deref().map_or("-".into(), hex), hex(&c.after))).collect();
        if let Some(folder) = self.saved.parent() {
            fs::create_dir_all(folder)?;
        }
        // Never half a file.
        let new = self.saved.with_extension("new");
        fs::write(&new, text)?;
        fs::rename(new, &self.saved)
    }

    /// Nothing changes if what was there before can't be saved.
    pub fn set(&self, p: &Program, on: bool) -> bool {
        if p.id.contains(['\t', '\n', '\r']) {
            return false;
        }
        let (mut changes, key) = (self.changes(), (p.place.to_string(), p.id.clone()));
        let now = self.value(p.place, &p.id);
        if is_on(now.as_deref()) == on {
            return true;
        }
        // If someone else changed it since, that is what to go back to.
        let before = changes.remove(&key).filter(|c| now.as_ref() == Some(&c.after)).map_or(now, |c| c.before);
        if is_on(before.as_deref()) == on {
            return self.write(p.place, &p.id, before.as_deref()) && self.save(&changes).is_ok();
        }
        let after = switch(on);
        changes.insert(key, Change { before, after: after.clone() });
        self.save(&changes).is_ok() && self.write(p.place, &p.id, Some(&after))
    }

    pub fn changed(&self) -> usize {
        self.changes().len()
    }

    /// Puts back everything that Still changed. What someone else changed since stays as it is.
    pub fn undo(&self) {
        let mut left = self.changes();
        left.retain(|(place, id), c| self.value(place, id).as_ref() == Some(&c.after) && !self.write(place, id, c.before.as_deref()));
        let _ = self.save(&left);
    }
}

pub fn print() {
    crate::measure::console();
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let Some(s) = Startup::new() else { return };
    println!("Starts with Windows for you. MB is what runs from its folder now.\n");
    for p in s.read() {
        println!("{:<4}{:>7} MB  {}", if p.on { "on" } else { "off" }, p.using / 1_048_576, p.name);
    }
    println!("\nPrograms that start for every user need an administrator, so they aren't here.");
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Place(Startup);
    impl Place {
        fn new(name: &str) -> Self {
            let id = format!("{name}-{}", std::process::id());
            let s = Startup { root: format!(r"Software\StillTest-{id}\"), folder: None, saved: std::env::temp_dir().join(format!("still-{id}")).join("startup.txt") };
            let run = CURRENT_USER.create(format!("{}{LIST}", s.root)).unwrap();
            for n in ["Never touched", "Was on", "Was off"] {
                run.set_string(n, r#""C:\Tools\One\one.exe" -quiet"#).unwrap();
            }
            assert!(s.write("Run", "Was on", Some(&[6, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])));
            assert!(s.write("Run", "Was off", Some(&[1, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9])));
            Self(s)
        }
        fn all(&self) -> Vec<Option<Vec<u8>>> {
            ["Never touched", "Was on", "Was off"].map(|n| self.0.value("Run", n)).into()
        }
        fn set(&self, name: &str, on: bool) {
            let p = self.0.read().into_iter().find(|p| p.name == name).unwrap();
            assert!(self.0.set(&p, on));
            assert_eq!(self.0.read().into_iter().find(|p| p.name == name).unwrap().on, on);
        }
    }
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(self.0.root.trim_end_matches('\\'));
            let _ = fs::remove_dir_all(self.0.saved.parent().unwrap());
        }
    }

    #[test]
    fn undo_puts_back_every_byte() {
        let p = Place::new("undo");
        let before = p.all();
        for round in 0..3 {
            p.set("Never touched", false);
            p.set("Was on", false);
            p.set("Was off", true);
            if round == 1 {
                p.set("Was on", true);
                p.set("Was on", false);
            }
            assert_eq!(p.0.changed(), 3);
            p.0.undo();
            assert_eq!(p.all(), before);
            assert_eq!(p.0.changed(), 0);
            assert!(!p.0.saved.exists());
        }
    }

    #[test]
    fn back_by_hand_is_also_exact() {
        let p = Place::new("hand");
        let before = p.all();
        p.set("Never touched", false);
        p.set("Never touched", true);
        assert_eq!((p.all(), p.0.changed()), (before, 0));
    }

    #[test]
    fn leaves_what_others_changed() {
        let p = Place::new("others");
        p.set("Was on", false);
        let theirs = vec![2u8; 12];
        assert!(p.0.write("Run", "Was on", Some(&theirs)));
        p.0.undo();
        assert_eq!(p.0.value("Run", "Was on"), Some(theirs));
        assert_eq!(p.0.changed(), 0);
    }

    #[test]
    fn nothing_changes_if_it_cannot_be_saved() {
        let mut p = Place::new("save");
        let before = p.all();
        let file = p.0.saved.clone();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "").unwrap();
        // A file where the folder should be.
        p.0.saved = file.join("startup.txt");
        let one = p.0.read().into_iter().find(|p| p.name == "Was on").unwrap();
        assert!(!p.0.set(&one, false));
        assert_eq!(p.all(), before);
        p.0.saved = file;
    }

    #[test]
    fn finds_the_program_and_what_belongs_to_it() {
        let of = |c: &str| program_of(c).unwrap().to_string_lossy().into_owned();
        assert_eq!(of(r#""C:\A b\x.exe" --y"#), r"C:\A b\x.exe");
        assert_eq!(of(r"C:\A b\x.EXE /y"), r"C:\A b\x.EXE");
        assert_eq!(friendly("electron.app.Loom", None), "Loom");
        assert_eq!(friendly("GoogleChromeAutoLaunch_FCA8", None), "GoogleChrome");
        assert_eq!(friendly("MixPadRunOnStartup", None), "MixPad");
        assert_eq!(friendly(r"Target\P0000", Some(Path::new(r"C:\P\status.exe"))), "status");
        let (one, w) = (Path::new(r"C:\Apps\One\one.exe"), r"C:\Windows");
        assert!(belongs(r"c:\apps\one\1.2\helper.exe", one, w));
        assert!(!belongs(r"C:\Apps\One more\x.exe", one, w));
        assert!(!belongs(r"C:\Windows\System32\cmd.exe", Path::new(r"C:\Windows\System32\rundll32.exe"), w));
        assert!(!belongs(r"C:\Apps\Two\two.exe", Path::new(r"C:\Apps\one.exe"), w));
    }
}
