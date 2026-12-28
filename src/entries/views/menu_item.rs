use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
use crate::shared::ui::{self, Ring as _};

pub(super) fn menu_item(
    focus: gpui::FocusHandle,
    id: &'static str,
    icon: Icon,
    label: impl Into<gpui::SharedString>,
    color: gpui::Rgba,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let p = theme::palette();
    let aria = label.into().to_string();
    let label: gpui::SharedString = aria.clone().into();
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .h(px(32.0))
        .mx(px(4.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover))
        .role(gpui::Role::MenuItem)
        .aria_label(aria)
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(move |event, window, cx| {
            on_click(event, window, cx);
            focus.focus(window, cx);
        })
        .child(theme::icon(icon, 14.0, color))
        .child(ui::text(label, 14.5, color))
}
