use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, Context, CursorStyle, DragMoveEvent, IntoElement, ParentElement, Render, Styled,
    Window, div, px,
};

use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let width = window.viewport_size().width.as_f32();
    let compact = width < theme::BREAKPOINT;
    if compact {
        let editing_entry = app
            .boxes
            .session
            .as_ref()
            .and_then(|s| {
                let id = s.editing_entry.as_deref()?;
                (!s.is_folder(id)).then_some(id)
            })
            .map(str::to_owned);
        let body = if editing_entry.is_some() {
            editor(app, window, cx, false)
        } else {
            content(app, window, cx, true)
        };
        return div().size_full().bg(p.paper).child(body).into_any_element();
    }

    let tree_handle = ui::scroll_handle("drive-tree-scroll", window, cx);
    let tree_gutter = ui::gutter(&tree_handle, cx);
    let tree_panel = div()
        .w(px(app.drive_width))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .bg(p.panel)
        .p(px(theme::PAGE))
        .child(tree_head(app, cx))
        .child(
            div()
                .relative()
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    div()
                        .id("drive-tree-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&tree_handle)
                        .pr(px(tree_gutter))
                        .child(div().w_full().pt(px(6.0)).child(tree_view(
                            app,
                            window,
                            cx,
                            Some((&tree_handle, window.viewport_size().height.as_f32())),
                        ))),
                )
                .child(ui::scroll_fade(&tree_handle, p.panel))
                .child(ui::scrollbar(
                    "drive-tree",
                    &tree_handle,
                    0.0,
                    compact,
                    window,
                    cx,
                )),
        );

    let main = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .bg(p.paper)
        .child(content(app, window, cx, false));
    let max_width = 360.0_f32;
    let resize = div()
        .id("drive-resize-handle")
        .debug_selector(|| "drive-resize-handle".to_owned())
        .absolute()
        .left(px(app.drive_width - 3.0))
        .top_0()
        .bottom_0()
        .w(px(6.0))
        .cursor(CursorStyle::ResizeLeftRight)
        .occlude()
        .on_drag(
            PanelDrag {
                width: app.drive_width,
                origin: app.drive_width,
                max: max_width,
            },
            |_, _, _, cx| cx.new(|_| PanelDragPreview),
        )
        .on_drag_move(
            cx.listener(|this, event: &DragMoveEvent<PanelDrag>, _, cx| {
                let drag = event.drag(cx).clone();
                let width = (drag.width + (event.event.position.x.as_f32() - drag.origin))
                    .clamp(180.0, drag.max);
                if (this.drive_width - width).abs() > 0.01 {
                    this.drive_width = width;
                    cx.notify();
                }
            }),
        );
    div()
        .relative()
        .flex()
        .w_full()
        .h_full()
        .min_h(px(0.0))
        .child(tree_panel)
        .child(main)
        .child(resize)
        .into_any_element()
}

#[derive(Clone)]
struct PanelDrag {
    width: f32,
    origin: f32,
    max: f32,
}

struct PanelDragPreview;

impl Render for PanelDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
