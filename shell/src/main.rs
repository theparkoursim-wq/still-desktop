//! Still over the real Windows: a bar with the windows that are open, and a panel to open programs.

#![windows_subsystem = "windows"]

#[cfg(windows)]
mod guard;
#[cfg(windows)]
mod host;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod measure;
#[cfg(windows)]
mod programs;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod tasks;

const HELP: &str = "still-shell            try Still's bar, above the one Windows has
still-shell --replace  use it in place of the one Windows has, until you quit
still-shell --restore  show the bar of Windows again
still-shell --startup  what starts with Windows, and the memory it uses now
still-shell --measure  what the shell of Windows and Still cost on this computer
";

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |s: &String| s.parse::<isize>().ok();
    match args.first().map(String::as_str) {
        None => host::run(false, None),
        Some("--replace") => host::run(true, args.get(1).and_then(number)),
        Some("--restore") => {
            guard::restore();
            Ok(())
        }
        Some("--guard") => {
            guard::watch(args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0), args.get(2).and_then(number).unwrap_or(0));
            Ok(())
        }
        Some("--startup") => {
            startup::print();
            Ok(())
        }
        Some("--everyone") => {
            let orders: Vec<&str> = args[1..].iter().map(String::as_str).collect();
            std::process::exit(i32::from(!startup::administrator(&orders)))
        }
        Some("--measure") => {
            measure::print();
            Ok(())
        }
        Some(_) => {
            measure::console();
            print!("{HELP}");
            Ok(())
        }
    }
}

#[cfg(not(windows))]
fn main() {
    print!("This one is only for Windows. `still-desktop` runs here.\n\n{HELP}");
}
