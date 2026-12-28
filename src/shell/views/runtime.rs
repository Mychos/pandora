use gpui::Window;

#[cfg(target_os = "linux")]
pub fn pinnable(w: &Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    matches!(
        HasWindowHandle::window_handle(w).map(|handle| handle.as_raw()),
        Ok(RawWindowHandle::Xcb(_)) | Ok(RawWindowHandle::Xlib(_))
    )
}

#[cfg(not(target_os = "linux"))]
pub fn pinnable(_: &Window) -> bool {
    true
}

#[cfg(target_os = "linux")]
pub fn pin(w: &Window, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = match HasWindowHandle::window_handle(w)?.as_raw() {
        RawWindowHandle::Xcb(h) => h.window.get(),
        RawWindowHandle::Xlib(h) => h.window as u32,
        _ => return Ok(()),
    };
    std::thread::Builder::new()
        .name("pandora-pin".into())
        .spawn(move || {
            if let Err(error) = apply_pin(id, enabled) {
                eprintln!("Pandora pin: {error}");
            }
        })?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn apply_pin(id: u32, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::{connection::Connection, protocol::xproto::*};
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let state = conn.intern_atom(false, b"_NET_WM_STATE")?.reply()?.atom;
    let above = conn
        .intern_atom(false, b"_NET_WM_STATE_ABOVE")?
        .reply()?
        .atom;
    let message = ClientMessageEvent::new(32, id, state, [enabled as u32, above, 0, 1, 0]);
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
        message,
    )?
    .check()?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn pin(_w: &Window, _enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}
