use gpui::Focusable as _;
use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement, Styled, div, px};
use gpui_kit::component::input::InputState;

use crate::shared::theme::{self};
use crate::shared::ui::{self};
use crate::shell::views::state::App;

pub(crate) fn secret_row(
    state: &Entity<InputState>,
    key: &str,
    busy: bool,
    cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let masked = state.read(cx).presentation().is_masked();
    let field = state.read(cx).presentation().placeholder().to_string();
    let target = state.clone();
    let height = if key == "unlock_code" { 36.0 } else { 35.0 };
    let height = if ui::compact() { height + 6.0 } else { height };
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(ui::field_sized(state, busy, height, 11.0, false)),
        )
        .child(ui::icon_button(
            format!("reveal-{key}"),
            if masked {
                theme::Icon::Eye
            } else {
                theme::Icon::EyeOff
            },
            p.muted,
            16.0,
            ui::field_height(),
            !busy,
            format!("{} {field}", if masked { "Show" } else { "Hide" }),
            move |_, window, cx| {
                target.update(cx, |state, cx| {
                    state.toggle_masked(window, cx);
                    state.focus_handle(cx).focus(window, cx);
                });
            },
        ))
        .into_any_element()
}
