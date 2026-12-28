use gpui::{AnyElement, Context, Window};

use crate::shell::views::state::App;

pub(crate) fn brand_picker_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    crate::entries::views::brand_picker(app, window, cx)
}
