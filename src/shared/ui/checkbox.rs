use super::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, ElementId, InteractiveElement, ParentElement, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::shared::theme::{self};
pub fn checkbox(
    id: impl Into<ElementId>,
    checked: bool,
    text_label: impl Into<SharedString>,
    on_change: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label: SharedString = text_label.into();
    checkbox_named(id, checked, label.clone(), label, on_change)
}

pub fn checkbox_named(
    id: impl Into<ElementId>,
    checked: bool,
    text_label: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    on_change: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let p = theme::palette();
    let label: SharedString = text_label.into();
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .role(Role::CheckBox)
        .aria_label(aria_label)
        .aria_toggled(gpui::accesskit::Toggled::True)
        .when(!checked, |d| {
            d.aria_toggled(gpui::accesskit::Toggled::False)
        })
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(move |event, window, cx| {
            on_change(event, window, cx);
            restore_later(window, cx);
        })
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if checked { theme::ACCENT } else { p.hair })
                .bg(if checked { theme::ACCENT } else { p.elev })
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |d| {
                    d.child(theme::icon(theme::Icon::Check, 11.0, theme::rgb(0xffffff)))
                }),
        )
        .child(text(label, theme::BODY, p.text))
}
