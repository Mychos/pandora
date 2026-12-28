use gpui::prelude::FluentBuilder as _;
use gpui::{Div, InteractiveElement, ParentElement, Styled, div, px};
use gpui_kit::component::input::{Input, InputState};

use crate::shared::theme;

pub(super) const INSET: f32 = 10.0;

// GPUI adds a one-pixel border inside the field. The original form uses
// 12 px horizontal margins for credentials and 10 px for record fields.
pub fn credential_field(state: &gpui::Entity<InputState>, disabled: bool) -> Div {
    field_sized(
        state,
        disabled,
        if super::compact() { 41.0 } else { 35.0 },
        11.0,
        false,
    )
}

pub fn record_field(state: &gpui::Entity<InputState>, disabled: bool) -> Div {
    field_sized(state, disabled, 32.0, 9.0, false)
}

pub fn field_height() -> f32 {
    36.0
}

pub fn field(state: &gpui::Entity<InputState>, disabled: bool) -> Div {
    field_sized(state, disabled, 36.0, INSET, false)
}

pub fn field_mono(state: &gpui::Entity<InputState>, disabled: bool) -> Div {
    field_sized(state, disabled, 30.0, 9.0, true)
}

pub fn field_sized(
    state: &gpui::Entity<InputState>,
    disabled: bool,
    height: f32,
    pad: f32,
    mono: bool,
) -> Div {
    let p = theme::palette();
    let input = Input::new(state)
        .appearance(false)
        .bordered(false)
        .focus_bordered(false)
        .disabled(disabled)
        .w_full()
        .pl(px(pad))
        .pr(px(pad))
        .text_size(px(if mono { 14.0 } else { 15.0 }));
    let input = if disabled {
        input.cursor_default()
    } else {
        input.cursor_text()
    };
    let input = if mono {
        input.font_family(theme::MONO)
    } else {
        input
    };
    div()
        .h(px(super::grow_target(height)))
        .w_full()
        .min_w(px(0.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .bg(p.elev)
        .border_1()
        .border_color(p.elev)
        .flex()
        .items_center()
        .when(disabled, |d| d.opacity(0.5))
        .block_mouse_except_scroll()
        .child(
            div()
                .relative()
                .when(mono, |d| d.top(px(1.0)))
                .w_full()
                .child(input),
        )
}
