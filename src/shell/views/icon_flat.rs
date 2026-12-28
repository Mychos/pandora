use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT};
use crate::shared::ui::{self, Ring as _};
#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_flat(
    id: &'static str,
    icon: theme::Icon,
    color: gpui::Rgba,
    enabled: bool,
    side: f32,
    glyph: f32,
    rule: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .relative()
        .w(px(side))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .when(enabled, |d| {
            d.hover(|s| s.bg(theme::palette().hover))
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
        })
        .when(
            !enabled && !(icon == theme::Icon::Back && (glyph - 15.0).abs() < 0.01),
            |d| d.opacity(0.5),
        )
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
        .child({
            let shift = if crate::shared::ui::compact() {
                0.0
            } else {
                1.0
            };
            div()
                .relative()
                .top(px(shift))
                .child(theme::window_icon(icon, glyph, color, !enabled))
                .into_any_element()
        })
        .into_any_element()
}
