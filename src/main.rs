#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
fn main() {
    simple_shell::win::main()
}
#[cfg(target_os = "macos")]
fn main() {
    simple_shell::mac::main()
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("Simple Shell runs on Windows and macOS. Use the `preview` binary to render its screens here.");
}
