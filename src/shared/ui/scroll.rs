use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::shared::theme::{self, ACCENT};
pub fn scroll_handle<T: 'static>(
    key: &'static str,
    window: &mut Window,
    cx: &mut Context<T>,
) -> gpui::ScrollHandle {
    window
        .use_keyed_state(ElementId::Name(key.into()), cx, |_, _| {
            gpui::ScrollHandle::default()
        })
        .read(cx)
        .clone()
}

#[derive(Clone, Default)]
struct DragState(Rc<RefCell<DragValues>>);

#[derive(Default)]
struct DragValues {
    grab: f32,
    last_y: f32,
    dragging: bool,
}

struct ScrollThumbDrag;

struct ScrollDragPreview;

impl Render for ScrollDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

const BAR_WIDTH: f32 = 4.0;
const MIN_HANDLE: f32 = 12.0;
// Reserve the same space before the first frame and after filtering.
pub const SCROLL_GAP: f32 = 8.0;
pub const SCROLL_SPACE: f32 = BAR_WIDTH + SCROLL_GAP;

struct Bar {
    viewport: f32,
    max: f32,
    offset: f32,
    thumb: Option<(f32, f32)>,
}

impl Bar {
    fn travel(&self) -> f32 {
        self.thumb
            .map(|(_, h)| (self.viewport - h).max(0.0))
            .unwrap_or(0.0)
    }
}

fn thumb_geometry(viewport: f32, max: f32, offset: f32) -> Option<(f32, f32)> {
    if max <= 0.5 || viewport <= 1.0 {
        return None;
    }
    let content = viewport + max;
    let h = (viewport * viewport / content).max(MIN_HANDLE);
    let travel = (viewport - h).max(0.0);
    let top = offset.clamp(0.0, max) / max * travel;
    Some((top, h))
}

fn measure(handle: &gpui::ScrollHandle) -> Bar {
    let viewport = handle.bounds().size.height.as_f32().max(1.0);
    let max = handle.max_offset().y.as_f32().max(0.0);
    let offset = (-handle.offset().y.as_f32()).clamp(0.0, max);
    let thumb = thumb_geometry(viewport, max, offset);
    Bar {
        viewport,
        max,
        offset,
        thumb,
    }
}

// Full-page scrollers have padding inside their viewport, unlike inset lists.
// Keep the same gap between content and thumb as the reserved gutter does.
pub fn page_rail(margin: f32) -> f32 {
    (margin - SCROLL_SPACE).max(0.0)
}

/// Reserve the scrollbar gutter only while the list actually overflows.
pub fn gutter<T: 'static>(handle: &gpui::ScrollHandle, cx: &mut Context<T>) -> f32 {
    let overflows = handle.max_offset().y.as_f32() > 0.5;
    let handle = handle.clone();
    let view = cx.entity_id();
    cx.defer(move |cx| {
        if (handle.max_offset().y.as_f32() > 0.5) != overflows {
            cx.notify(view);
        }
    });
    if overflows { SCROLL_SPACE } else { 0.0 }
}

pub fn scrollbar<T: 'static>(
    key: &'static str,
    handle: &gpui::ScrollHandle,
    inset: f32,
    compact: bool,
    window: &mut Window,
    cx: &mut Context<T>,
) -> impl IntoElement + use<T> {
    let p = theme::palette();
    let drag = window
        .use_keyed_state(
            ElementId::Name(format!("{key}-scrollbar-drag").into()),
            cx,
            |_, _| DragState::default(),
        )
        .read(cx)
        .clone();
    let dragging = {
        let mut state = drag.0.borrow_mut();
        if !cx.has_active_drag() {
            state.dragging = false;
        }
        state.dragging
    };
    let group = format!("{key}-scrollbar-track");
    // Keep the touch target within the space between the content and the edge.
    let rail_right = if compact { (8.0 - inset).max(0.0) } else { 0.0 };
    let wrapper_right = inset - rail_right;
    let hit_width = if compact {
        SCROLL_SPACE + rail_right - inset
    } else {
        BAR_WIDTH
    };
    let mut wrapper = div()
        .id(ElementId::Name(format!("{key}-scrollbar").into()))
        .debug_selector(move || format!("{key}-scrollbar"))
        .group(group.clone())
        .block_mouse_except_scroll()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(wrapper_right))
        .w(px(hit_width))
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(rail_right))
                .w(px(BAR_WIDTH))
                .rounded(px(6.0))
                .bg(p.rail),
        );
    let press_handle = handle.clone();
    let press_drag = drag.clone();
    let press = cx.listener(move |_: &mut T, event: &gpui::MouseDownEvent, _, cx| {
        let bar = measure(&press_handle);
        let Some((thumb_top, thumb_h)) = bar.thumb else {
            return;
        };
        let track_top = press_handle.bounds().top().as_f32();
        let y = event.position.y.as_f32();
        let rel = y - track_top;
        let mut state = press_drag.0.borrow_mut();
        state.dragging = false;
        if compact {
            state.last_y = y;
            state.grab = 0.0;
        } else if rel >= thumb_top && rel <= thumb_top + thumb_h {
            state.grab = rel - thumb_top;
        } else {
            let travel = bar.travel();
            if travel <= 0.0 {
                return;
            }
            let new_top = (rel - thumb_h / 2.0).clamp(0.0, travel);
            state.grab = rel - new_top;
            press_handle.set_offset(gpui::point(px(0.0), px(-(new_top / travel * bar.max))));
        }
        cx.notify();
    });
    let drag_handle = handle.clone();
    let drag_start = drag.clone();
    let drag_state = drag;
    let move_listener = cx.listener(
        move |_: &mut T, event: &gpui::DragMoveEvent<ScrollThumbDrag>, _, cx| {
            let bar = measure(&drag_handle);
            if bar.thumb.is_none() || bar.max <= 0.5 {
                return;
            }
            let y = event.event.position.y.as_f32();
            if compact {
                let ratio = (bar.viewport + bar.max) / bar.viewport;
                let mut state = drag_state.0.borrow_mut();
                let delta = y - state.last_y;
                state.last_y = y;
                let offset = (bar.offset + delta * ratio).clamp(0.0, bar.max);
                drop(state);
                drag_handle.set_offset(gpui::point(px(0.0), px(-offset)));
                cx.notify();
                return;
            }
            let track_top = drag_handle.bounds().top().as_f32();
            let travel = bar.travel();
            if travel <= 0.0 {
                return;
            }
            let grab = drag_state.0.borrow().grab;
            let desired = (y - track_top - grab).clamp(0.0, travel);
            drag_handle.set_offset(gpui::point(px(0.0), px(-(desired / travel * bar.max))));
            cx.notify();
        },
    );
    wrapper = wrapper
        .cursor_grab()
        .active(|s| s.cursor_grabbing())
        .on_mouse_down(MouseButton::Left, press)
        .on_drag(ScrollThumbDrag, move |_, _, _, cx| {
            drag_start.0.borrow_mut().dragging = true;
            cx.new(|_| ScrollDragPreview)
        })
        .on_drag_move(move_listener);

    // The preceding scroller updates its handle during prepaint. Build the track
    // afterwards, in the same frame, with no second layout of the content.
    let handle = handle.clone();
    gpui::container_query(move |_, _, _| {
        let Some((top, height)) = measure(&handle).thumb else {
            return div();
        };
        div().relative().size_full().child(
            wrapper.child(
                div()
                    .id(ElementId::Name(format!("{key}-thumb").into()))
                    .group_active(group, move |s| s.bg(ACCENT))
                    .hover(move |s| s.bg(p.faint))
                    .cursor_grab()
                    .absolute()
                    .right(px(rail_right))
                    .top(px(top))
                    .w(px(BAR_WIDTH))
                    .h(px(height))
                    .rounded(px(6.0))
                    .bg(if dragging { ACCENT } else { p.hair }),
            ),
        )
    })
    .absolute()
    .top_0()
    .left_0()
}

pub(crate) fn visible_window(
    total: usize,
    scrolled: f32,
    viewport: f32,
    pitch: f32,
    overscan: usize,
    min_total: usize,
) -> Option<(usize, usize)> {
    if total <= min_total || pitch <= 0.0 {
        return None;
    }
    let first = (scrolled.max(0.0) / pitch).floor() as usize;
    let visible = (viewport.max(pitch) / pitch).ceil() as usize + 2;
    let start = first.saturating_sub(overscan).min(total);
    let end = (first + visible + overscan).min(total);
    if start == 0 && end == total {
        None
    } else {
        Some((start, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_geometry_matches_the_original_scroll_bar() {
        assert_eq!(thumb_geometry(600.0, 0.0, 0.0), None);
        let (top, h) = thumb_geometry(600.0, 400.0, 0.0).unwrap();
        assert!((h - 360.0).abs() < 0.01);
        assert_eq!(top, 0.0);
        let (top, _) = thumb_geometry(600.0, 400.0, 400.0).unwrap();
        assert!((top - 240.0).abs() < 0.01);
        let (_, h) = thumb_geometry(100.0, 100_000.0, 0.0).unwrap();
        assert_eq!(h, 12.0);
    }
}
