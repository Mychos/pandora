use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px};

use super::*;
use crate::shared::theme::{self, ACCENT};
use crate::shared::ui::{self, Ring as _};
#[allow(clippy::too_many_arguments)]
pub(crate) fn bar_icon(
    id: &'static str,
    icon: theme::Icon,
    color: gpui::Rgba,
    glyph: f32,
    side: f32,
    height: f32,
    rule: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .relative()
        .w(px(side))
        .h(px(if side > 40.0 || crate::shared::ui::compact() {
            height
        } else {
            28.0
        }))
        .flex()
        .items_center()
        .justify_center()
        .hover(|s| s.bg(theme::palette().hover))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label(icon.label())
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(move |event, window, cx| {
            on_click(event, window, cx);
            ui::restore_later(window, cx);
        })
        .when(rule, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(2.0))
                    .bg(ACCENT),
            )
        })
        .child(if icon == theme::Icon::X {
            close_glyph(color, height, 2.0, 2.0).into_any_element()
        } else {
            let shift = if crate::shared::ui::compact() {
                0.0
            } else {
                1.0
            };
            div()
                .relative()
                .top(px(shift))
                .left(px(shift))
                .child(theme::window_icon(icon, glyph, color, false))
                .into_any_element()
        })
        .into_any_element()
}
