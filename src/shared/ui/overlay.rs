use gpui::AnimationExt as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::shared::theme::{self};
// Pandora's requested dimensions describe the inside of the frame.
const EDGE: f32 = 16.0;
fn frame(compact: bool) -> f32 {
    2.0 * (super::card_padding(compact) + 1.0)
}

fn body_height(window: &Window) -> f32 {
    let size = window.viewport_size();
    let chrome = if size.width.as_f32() < theme::BREAKPOINT {
        2.0 * theme::NAV
    } else {
        theme::CHROME
    };
    (size.height.as_f32() - chrome).max(0.0)
}

pub fn editor_height(window: &Window, drive: bool) -> f32 {
    let body = body_height(window);
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    if compact {
        return (body - 2.0 * theme::page(true)).max(0.0);
    }
    let room = (body - 2.0 * EDGE - frame(false)).max(0.0);
    if drive {
        (body * 0.8).max(320.0).min(room)
    } else {
        room
    }
}

pub fn editor_scroll<T: 'static>(
    key: &'static str,
    content: AnyElement,
    window: &mut Window,
    cx: &mut gpui::Context<T>,
) -> gpui::Div {
    let handle = super::scroll_handle(key, window, cx);
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let gutter = if compact { super::SCROLL_SPACE } else { 0.0 };
    let inset = if compact { 0.0 } else { -super::SCROLL_SPACE };
    div()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(
            div()
                .id(key)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .pr(px(gutter))
                .child(
                    div()
                        .w_full()
                        .min_h(gpui::relative(1.0))
                        .flex()
                        .flex_col()
                        .child(content),
                ),
        )
        .child(super::scrollbar(key, &handle, inset, compact, window, cx))
}

pub fn overlay(
    id: &'static str,
    title: impl Into<SharedString>,
    window: &Window,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    width: f32,
    body: AnyElement,
) -> AnyElement {
    let p = theme::palette();
    let viewport = window.viewport_size();
    let compact = viewport.width.as_f32() < theme::BREAKPOINT;
    let available = (viewport.width.as_f32() - 2.0 * EDGE).max(0.0);
    let panel_width = (width + frame(false)).min(available);
    let max_height = (body_height(window) - 2.0 * EDGE).max(0.0);
    let content = if compact {
        div()
            .w_full()
            .min_w(px(0.0))
            .flex_none()
            .child(body)
            .into_any_element()
    } else {
        body
    };
    let panel = div()
        .id(ElementId::Name(format!("{id}-panel").into()))
        .debug_selector(move || format!("{id}-panel"))
        .relative()
        .when(compact, |d| {
            d.size_full()
                .flex()
                .flex_col()
                .bg(p.paper)
                .p(px(theme::page(true)))
        })
        .when(!compact, |d| {
            d.w(px(panel_width))
                .max_w(px(panel_width))
                .max_h(px(max_height))
                .rounded(px(12.0))
                .border_1()
                .border_color(p.hair)
                .bg(p.panel)
                .p(px(super::card_padding(false)))
        })
        .overflow_y_scroll()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .occlude()
        .role(gpui::Role::Dialog)
        .aria_label(title)
        .a11y_synthetic_children(|builder| builder.parent_node().set_modal())
        .child(content);
    let shell = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center();
    if compact {
        shell.child(panel).into_any_element()
    } else {
        let scrim = div()
            .id(ElementId::Name(format!("{id}-scrim").into()))
            .absolute()
            .inset_0()
            .occlude()
            .on_click(on_close);
        shell
            .bg(p.scrim)
            .child(scrim)
            .child(panel.with_animation(
                ElementId::Name(format!("{id}-panel-appear").into()),
                super::motion::enter(170),
                |panel, delta| {
                    panel
                        .top(px(8.0 * (1.0 - delta)))
                        .opacity(0.65 + 0.35 * delta)
                },
            ))
            .into_any_element()
    }
}
