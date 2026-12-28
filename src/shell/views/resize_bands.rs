use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, MouseButton, ParentElement,
    ResizeEdge, Styled, div, px,
};

use super::*;
pub(crate) fn resize_bands(cx: &mut Context<App>) -> AnyElement {
    const EDGE: f32 = 6.0;
    fn band(
        edge: ResizeEdge,
        cursor: CursorStyle,
        area: impl FnOnce(gpui::Div) -> gpui::Div,
        cx: &mut Context<App>,
    ) -> AnyElement {
        area(div().absolute().cursor(cursor).occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                this.moved(cx);
                window.start_window_resize(edge);
                cx.stop_propagation();
            }),
        ))
        .into_any_element()
    }
    let strip = px(EDGE);
    div()
        .absolute()
        .inset_0()
        .child(band(
            ResizeEdge::Left,
            CursorStyle::ResizeLeftRight,
            |d| d.left_0().top(strip).bottom(strip).w(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::Right,
            CursorStyle::ResizeLeftRight,
            |d| d.right_0().top(strip).bottom(strip).w(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::Top,
            CursorStyle::ResizeUpDown,
            |d| d.top_0().left(strip).right(strip).h(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::Bottom,
            CursorStyle::ResizeUpDown,
            |d| d.bottom_0().left(strip).right(strip).h(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::TopLeft,
            CursorStyle::ResizeUpLeftDownRight,
            |d| d.left_0().top_0().w(strip).h(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::TopRight,
            CursorStyle::ResizeUpRightDownLeft,
            |d| d.right_0().top_0().w(strip).h(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::BottomLeft,
            CursorStyle::ResizeUpRightDownLeft,
            |d| d.left_0().bottom_0().w(strip).h(strip),
            cx,
        ))
        .child(band(
            ResizeEdge::BottomRight,
            CursorStyle::ResizeUpLeftDownRight,
            |d| d.right_0().bottom_0().w(strip).h(strip),
            cx,
        ))
        .into_any_element()
}
