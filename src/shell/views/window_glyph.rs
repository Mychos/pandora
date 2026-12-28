use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px};

use super::*;
use crate::shared::theme::{self};
use crate::shared::ui::Ring as _;
pub(crate) fn window_glyph(
    id: &'static str,
    maximize: bool,
    color: gpui::Rgba,
    side: f32,
    height: f32,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut slot = div()
        .id(id)
        .relative()
        .w(px(side))
        .h(px(if height > 40.0 { height } else { 28.0 }))
        .hover(|s| s.bg(theme::palette().hover))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label(if maximize { "Maximize" } else { "Minimize" })
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(on_click);
    let slot_top = ((height - 28.0) / 2.0).round();
    let shift = if height > 40.0 { slot_top } else { 0.0 };
    if maximize {
        let left = ((side - 9.0) / 2.0).round();
        let top = 10.0_f32;
        let row0 = (slot_top + top).round() as usize;
        for cy in 0..9 {
            for cx in 0..9 {
                let border = cy == 0 || cy == 8 || cx == 0 || cx == 8;
                let halo = cy == 1 || cy == 7 || cx == 1 || cx == 7;
                if !border && !halo {
                    continue;
                }
                let fill = if border {
                    color
                } else {
                    let mut fill = feather(color, bar_row_bg(height, row0 + cy), 26);
                    fill.b = ((fill.b * 255.0).round() as u8).saturating_sub(1) as f32 / 255.0;
                    fill
                };
                slot = slot.child(
                    div()
                        .absolute()
                        .left(px(left + cx as f32))
                        .top(px(shift + top + cy as f32))
                        .w(px(1.0))
                        .h(px(1.0))
                        .bg(fill),
                );
            }
        }
    } else {
        let row0 = (slot_top + 13.0).round() as usize;
        let up = feather(color, bar_row_bg(height, row0), 13);
        let down = feather(color, bar_row_bg(height, row0 + 2), 13);
        let left = (side - 10.0) / 2.0;
        slot = slot
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(shift + 13.0))
                    .w(px(10.0))
                    .h(px(1.0))
                    .bg(up),
            )
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(shift + 14.0))
                    .w(px(10.0))
                    .h(px(1.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(shift + 15.0))
                    .w(px(10.0))
                    .h(px(1.0))
                    .bg(down),
            );
    }
    slot.into_any_element()
}
