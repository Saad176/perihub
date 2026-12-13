#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod devices;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod window;
#[cfg(windows)]
fn main() {
    window::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Devices requires Windows 10/11 x64. For offline previews use cargo run --release --example preview.")
}
