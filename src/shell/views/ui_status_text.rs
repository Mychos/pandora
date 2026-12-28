use gpui::{IntoElement, ParentElement, Styled, div, px};

use crate::shared::theme::{self};
pub(crate) fn ui_status_text(text: String, color: gpui::Rgba) -> impl IntoElement {
    let max = (crate::shared::ui::viewport_width() - 40.0).clamp(120.0, 420.0);
    div()
        .max_w(px(max))
        .text_size(px(12.5))
        .font_family(theme::MONO)
        .text_color(color)
        .child(text)
}
