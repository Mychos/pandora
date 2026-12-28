use gpui::{Div, ElementId, InteractiveElement, ParentElement, Stateful, Styled, div, px};
use gpui_kit::component::input::{Input, InputState};

use crate::shared::theme::icon;
use crate::shared::theme::{self, Icon};
pub fn search_box(
    id: impl Into<ElementId>,
    state: &gpui::Entity<InputState>,
    height: f32,
) -> Stateful<Div> {
    let p = theme::palette();
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(12.0))
        .w_full()
        .child(div().relative().top(px(1.0)).child(icon(
            Icon::Search,
            crate::shared::ui::glyph(),
            p.faint,
        )))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .h(px(super::grow_target(height)))
                .rounded(px(6.0))
                .bg(p.elev)
                .flex()
                .items_center()
                .child(
                    Input::new(state)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .cursor_text()
                        .w_full()
                        .px(px(8.0))
                        .text_size(px(15.0)),
                ),
        )
}
