use super::*;
use gpui::{App, ClickEvent, Div, ParentElement, SharedString, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
pub fn dialog_header(
    title: impl Into<SharedString>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let p = theme::palette();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(label(title))
        .child(icon_button(
            "dialog-close",
            Icon::X,
            p.muted,
            15.0,
            28.0,
            true,
            "Close",
            on_close,
        ))
}
