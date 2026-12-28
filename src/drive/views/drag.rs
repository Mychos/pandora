use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui;

pub(super) struct PdfPanDrag;

pub(super) struct PdfPanPreview;

impl Render for PdfPanPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Clone)]
pub(super) struct DriveDrag {
    pub(super) id: SharedString,
    pub(super) name: SharedString,
}

pub(super) struct DriveDragPreview {
    pub(super) name: SharedString,
}

impl Render for DriveDragPreview {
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
            .child(theme::icon(Icon::File, 14.0, ACCENT))
            .child(ui::text(self.name.clone(), 14.5, p.text))
    }
}

#[derive(Clone)]
pub(super) struct FolderDrag {
    pub(super) id: SharedString,
    pub(super) name: SharedString,
}

pub(super) struct FolderDragPreview {
    pub(super) name: SharedString,
}

impl Render for FolderDragPreview {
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
            .child(theme::icon(Icon::Folder, 14.0, ACCENT))
            .child(ui::text(self.name.clone(), 14.5, p.text))
    }
}
