#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    pulse::windows::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Pulse's native overlay requires Windows.");
}
