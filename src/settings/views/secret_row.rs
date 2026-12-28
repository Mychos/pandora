use gpui::Focusable as _;
use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement, Styled, div, px};
use gpui_kit::component::input::InputState;

use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn secret_row(
    state: &Entity<InputState>,
    key: &str,
    label: &str,
    cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let masked = state.read(cx).presentation().is_masked();
    let target = state.clone();
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(ui::credential_field(state, false)),
        )
        .child(ui::icon_button(
            gpui::ElementId::Name(format!("settings-reveal-{key}").into()),
            if masked { Icon::Eye } else { Icon::EyeOff },
            p.muted,
            16.0,
            ui::field_height(),
            true,
            format!("{} {label}", if masked { "Show" } else { "Hide" }),
            move |_, window, cx| {
                target.update(cx, |state, cx| {
                    state.toggle_masked(window, cx);
                    state.focus_handle(cx).focus(window, cx);
                });
            },
        ))
        .into_any_element()
}
