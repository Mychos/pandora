use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui;

#[derive(Clone)]
pub(super) struct LoginDrag {
    pub(super) id: SharedString,
    pub(super) name: SharedString,
}

pub(super) struct LoginDragPreview {
    pub(super) name: SharedString,
}

impl Render for LoginDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        div()
            .px(px(12.0))
            .h(px(36.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(ACCENT)
            .bg(p.panel)
            .opacity(0.92)
            .child(theme::icon(Icon::Key, 14.0, ACCENT))
            .child(ui::text(self.name.clone(), 14.5, p.text))
    }
}
