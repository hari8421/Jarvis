// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = jarvis_desktop_lib::run() {
        eprintln!("[jarvis] failed to start: {error}");
        std::process::exit(1);
    }
}
