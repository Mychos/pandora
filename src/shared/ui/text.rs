use gpui::{Div, ParentElement, Rgba, SharedString, Styled, div, px, relative};

use crate::shared::theme::{self};
pub fn text(value: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    div()
        .min_w(px(0.0))
        .text_size(px(size))
        .text_color(color)
        .font_family(theme::FAMILY)
        .line_height(relative(1.35))
        .child(value.into())
}

pub fn strong(value: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    text(value, size, color)
}

pub fn mono(value: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    text(value, size, color).font_family(theme::MONO)
}

pub fn truncated(value: impl Into<SharedString>, size: f32, color: Rgba, bold: bool) -> Div {
    let _ = bold;
    text(value, size, color)
        .min_w(px(0.0))
        .whitespace_nowrap()
        .text_ellipsis()
}

pub fn hint(value: impl Into<SharedString>) -> Div {
    text(value, theme::SMALL, theme::palette().faint)
}

pub fn label(value: impl Into<SharedString>) -> Div {
    text(
        value.into().to_string().to_uppercase(),
        theme::SMALL,
        theme::palette().muted,
    )
}
