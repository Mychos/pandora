use super::*;
use gpui::{App, ClickEvent, Div, ParentElement, Styled, Window, div, px};
use gpui_kit::component::input::InputState;

use crate::shared::theme::{self, Icon};
pub fn path_field(
    state: &gpui::Entity<InputState>,
    disabled: bool,
    on_pick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let p = theme::palette();
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(credential_field(state, disabled)),
        )
        .child(icon_button_shift(
            "field-pick",
            Icon::Folder,
            p.muted,
            16.0,
            35.0,
            !disabled,
            "Choose a file…",
            1.0,
            on_pick,
        ))
}
