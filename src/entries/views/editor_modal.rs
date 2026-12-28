use gpui::{AnyElement, Context, Window};

use crate::entries::domain::View;
use crate::shell::views::state::App;

use super::*;
pub fn editor_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if let Some(session) = app.boxes.session.as_mut() {
        App::ensure_entries(session);
    }
    let s = app.boxes.session.as_ref()?;
    let id = s.selected.clone()?;
    s.login_index(&id)?;
    if app.generator.entry.is_some() || app.brand_picker || app.confirm.is_some() {
        return None;
    }
    if s.view != View::Folders {
        return None;
    }
    let _ = window;
    if s.show_new {
        return None;
    }
    Some(editor(app, window, cx, true))
}
