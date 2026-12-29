use super::*;
use gpui::{App, ClickEvent, Div, ParentElement, SharedString, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
pub fn dialog_header(
    title: impl Into<SharedString>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let p = theme::palette();
    let close = icon_button(
        "dialog-close",
        Icon::X,
        p.muted,
        15.0,
        28.0,
        true,
        "Close",
        on_close,
    );
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(label(title))
        .child(if super::compact() {
            close
        } else {
            close.mr(px(-10.0))
        })
}
