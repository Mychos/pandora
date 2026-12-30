use gpui::AppContext as _;
use gpui::DragMoveEvent;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, Context, CursorStyle, IntoElement, ParentElement, Render, Styled, Window, div, px,
};

use crate::entries::domain::View;
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let width = window.viewport_size().width.as_f32();
    let compact = width < theme::BREAKPOINT;
    let narrow = compact || width - app.list_width < theme::BREAKPOINT;
    if let Some(session) = app.boxes.session.as_mut() {
        App::ensure_entries(session);
    }
    let Some(session) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let view = session.view;
    let allow_drag = !window.last_input_was_touch();
    let has_login = session
        .selected
        .as_deref()
        .is_some_and(|id| session.login_index(id).is_some());

    if narrow {
        let body = if has_login && view == View::List {
            editor(app, window, cx, false)
        } else {
            let scroll_handle = ui::scroll_handle("entries-narrow-scroll", window, cx);
            let overflows = scroll_handle.max_offset().y.as_f32() > 0.5;
            let list_handle = scroll_handle.clone();
            let entity = cx.entity_id();
            cx.defer(move |cx| {
                if (list_handle.max_offset().y.as_f32() > 0.5) != overflows {
                    cx.notify(entity);
                }
            });
            let viewport = window.viewport_size().height.as_f32();
            div()
                .size_full()
                .bg(p.paper)
                .p(px(theme::page(true)))
                .flex()
                .flex_col()
                .child(head(app, cx, compact))
                .child(finder(app, cx, compact))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .child(
                            div()
                                .id("entries-narrow-scroll")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&scroll_handle)
                                .pr(px(if overflows { ui::SCROLL_SPACE } else { 0.0 }))
                                .child(div().w_full().child(match view {
                                    View::List => list(
                                        app,
                                        cx,
                                        allow_drag,
                                        compact,
                                        Some((&scroll_handle, viewport)),
                                    ),
                                    View::Folders => content(app, cx, compact, true),
                                })),
                        )
                        .child(ui::scroll_fade(&scroll_handle, p.paper))
                        .child(ui::scrollbar(
                            "entries-narrow",
                            &scroll_handle,
                            0.0,
                            compact,
                            window,
                            cx,
                        )),
                )
                .into_any_element()
        };
        return body;
    }

    if app.list_hidden && has_login && view == View::List {
        return editor(app, window, cx, false);
    }

    let side_handle = ui::scroll_handle("entries-side-scroll", window, cx);
    let side = div()
        .w(px(app.list_width))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .bg(p.panel)
        .p(px(theme::PAGE))
        .child(head(app, cx, compact))
        .child(finder(app, cx, compact))
        .child(
            div()
                .relative()
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    div()
                        .id("entries-side-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&side_handle)
                        .pr(px(ui::SCROLL_SPACE))
                        .child(div().w_full().child(match view {
                            View::List => list(
                                app,
                                cx,
                                allow_drag,
                                compact,
                                Some((&side_handle, window.viewport_size().height.as_f32())),
                            ),
                            View::Folders => tree(
                                app,
                                cx,
                                compact,
                                Some((&side_handle, window.viewport_size().height.as_f32())),
                            ),
                        })),
                )
                .child(ui::scroll_fade(&side_handle, p.panel))
                .child(ui::scrollbar(
                    "entries-side",
                    &side_handle,
                    0.0,
                    compact,
                    window,
                    cx,
                )),
        );

    let body = if view == View::Folders {
        let handle = ui::scroll_handle("entries-folder-scroll", window, cx);
        div()
            .size_full()
            .bg(p.paper)
            .p(px(theme::page(false)))
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .id("entries-folder-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&handle)
                            .pr(px(ui::SCROLL_SPACE))
                            .child(div().w_full().child(content(app, cx, compact, false))),
                    )
                    .child(ui::scroll_fade(&handle, p.paper))
                    .child(ui::scrollbar(
                        "entries-folder",
                        &handle,
                        0.0,
                        compact,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    } else if has_login {
        editor(app, window, cx, false)
    } else {
        div()
            .size_full()
            .bg(p.paper)
            .flex()
            .items_center()
            .justify_center()
            .child(div().relative().left(px(1.0)).child(ui::text(
                t("Nothing selected"),
                15.0,
                p.muted,
            )))
            .into_any_element()
    };
    let main = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .bg(p.paper)
        .child(body);

    let max_width = (width - theme::BREAKPOINT).clamp(260.0, 480.0);
    let resize = div()
        .id("entries-resize-handle")
        .debug_selector(|| "entries-resize-handle".to_owned())
        .absolute()
        .left(px(app.list_width - 3.0))
        .top_0()
        .bottom_0()
        .w(px(6.0))
        .cursor(CursorStyle::ResizeLeftRight)
        .occlude()
        .on_drag(
            PanelDrag {
                width: app.list_width,
                origin: app.list_width,
                max: max_width,
            },
            |_, _, _, cx| cx.new(|_| PanelDragPreview),
        )
        .on_drag_move(
            cx.listener(|this, event: &DragMoveEvent<PanelDrag>, _, cx| {
                let drag = event.drag(cx).clone();
                let width = (drag.width + (event.event.position.x.as_f32() - drag.origin))
                    .clamp(260.0, drag.max);
                if (this.list_width - width).abs() > 0.01 {
                    this.list_width = width;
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
        .child(side)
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
