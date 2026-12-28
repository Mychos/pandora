use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self};
use crate::shared::ui;
pub(crate) fn kv(label: &str, value: String, compact: bool, window: &Window) -> AnyElement {
    let compact = compact || crate::shared::ui::compact();
    let p = theme::palette();
    if compact {
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .py(px(4.0))
            .child(ui::label(label))
            .child(ui::truncated(value, 12.5, p.text, false))
            .into_any_element()
    } else {
        let run = gpui::TextRun {
            len: value.len(),
            font: gpui::Font {
                family: theme::FAMILY.into(),
                ..Default::default()
            },
            color: gpui::Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let width = window
            .text_system()
            .shape_line(value.clone().into(), px(12.5), &[run], None)
            .width()
            .as_f32();
        let rounded = (width * 32.0).round() / 32.0;
        let extra = if width.ceil() - rounded > 0.75 {
            1.0
        } else {
            0.0
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .w_full()
            .py(px(4.0))
            .child(ui::label(label))
            .child(
                div()
                    .relative()
                    .left(px(1.0 + extra))
                    .min_w(px(0.0))
                    .flex()
                    .justify_end()
                    .child(ui::truncated(value, 12.5, p.text, false)),
            )
            .into_any_element()
    }
}
