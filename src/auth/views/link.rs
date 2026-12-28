use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT};
use crate::shared::ui::{self, Ring as _};

pub(crate) fn link(
    id: &'static str,
    label: &str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let _p = theme::palette();
    div()
        .id(id)
        .cursor_pointer()
        .text_size(px(15.0))
        .text_color(ACCENT)
        .hover(|s| s.underline())
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(move |event, window, cx| {
            on_click(event, window, cx);
            ui::restore_later(window, cx);
        })
        .child(label.to_owned())
        .role(gpui::Role::Link)
        .aria_label(label.to_owned())
}
