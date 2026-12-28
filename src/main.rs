#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::fs::OpenOptions;

fn main() -> std::io::Result<()> {
    if std::env::args().skip(1).any(|arg| arg == "--native-host") {
        return pandora::bridge::host::run();
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()) {
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("WAYLAND_SOCKET");
        }
    }
    let dir = pandora_core::vault::store::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("pandora.lock"))?;
    lock.try_lock()?;

    pandora::run(gpui_kit::application());
    Ok(())
}
