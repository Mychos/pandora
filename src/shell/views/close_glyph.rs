use gpui::{IntoElement, ParentElement, Styled, div, px};

use super::*;
pub(crate) fn close_glyph(color: gpui::Rgba, height: f32, dx: f32, dy: f32) -> impl IntoElement {
    const PATTERN: [[u8; 10]; 10] = [
        [75, 88, 0, 0, 0, 0, 0, 0, 88, 75],
        [88, 255, 88, 0, 0, 0, 0, 88, 255, 88],
        [0, 88, 255, 88, 0, 0, 88, 255, 88, 0],
        [0, 0, 88, 255, 88, 88, 255, 88, 0, 0],
        [0, 0, 0, 88, 255, 255, 88, 0, 0, 0],
        [0, 0, 0, 88, 255, 255, 88, 0, 0, 0],
        [0, 0, 88, 255, 88, 88, 255, 88, 0, 0],
        [0, 88, 255, 88, 0, 0, 88, 255, 88, 0],
        [88, 255, 88, 0, 0, 0, 0, 88, 255, 88],
        [75, 88, 0, 0, 0, 0, 0, 0, 88, 75],
    ];
    let row0 = (height / 2.0 - 5.0).round() as usize;
    let mut glyph = div().relative().w(px(13.0)).h(px(13.0)).flex_none();
    for (cy, row) in PATTERN.iter().enumerate() {
        for (cx, &alpha) in row.iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            let fill = if alpha == 255 {
                color
            } else {
                let mut fill = feather(color, bar_row_bg(height, row0 + cy), alpha as u16);
                if alpha == 75 {
                    fill.g = ((fill.g * 255.0).round() as u8).saturating_sub(1) as f32 / 255.0;
                }
                fill
            };
            glyph = glyph.child(
                div()
                    .absolute()
                    .left(px(dx + cx as f32))
                    .top(px(dy + cy as f32))
                    .w(px(1.0))
                    .h(px(1.0))
                    .bg(fill),
            );
        }
    }
    glyph
}
