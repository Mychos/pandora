use super::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::shared::theme::{self};
pub type DropdownPick<T> = Box<dyn Fn(&mut T, &mut Context<T>)>;

pub fn dropdown<T: 'static>(
    label: impl Into<SharedString>,
    focus: gpui::FocusHandle,
    point: gpui::Point<gpui::Pixels>,
    items: Vec<(String, bool, DropdownPick<T>)>,
    window: &Window,
    on_dismiss: impl Fn(&mut T, &mut Context<T>) + 'static,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = theme::palette();
    let total = items.len();
    let viewport = window.viewport_size();
    let compact = viewport.width.as_f32() < theme::BREAKPOINT;
    let top = if compact { theme::NAV } else { theme::CHROME };
    let width = 170.0;
    let height = items.len() as f32 * 32.0 + 12.0;
    let x = point
        .x
        .as_f32()
        .min(viewport.width.as_f32() - width - 8.0)
        .max(8.0);
    let y = (point.y.as_f32() - top + 36.0)
        .min(viewport.height.as_f32() - top - height - 8.0)
        .max(8.0);
    let mut panel = div()
        .id("dropdown-panel")
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .flex()
        .flex_col()
        .py(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.hair)
        .bg(p.panel)
        .role(gpui::Role::Menu)
        .aria_label(label)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (index, (label, selected, pick)) in items.into_iter().enumerate() {
        let color = if selected { theme::ACCENT } else { p.text };
        let aria = label.clone();
        let item_focus = focus.clone();
        panel = panel.child(
            div()
                .id(ElementId::Name(format!("dropdown-item-{index}").into()))
                .debug_selector(move || format!("dropdown-item-{index}"))
                .h(px(32.0))
                .mx(px(4.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(move |s| s.bg(p.hover))
                .role(gpui::Role::MenuItemRadio)
                .aria_label(aria)
                .aria_selected(selected)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(total)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    pick(this, cx);
                    item_focus.focus(window, cx);
                }))
                .child(text(label, 14.5, color))
                .when(selected, |d| {
                    d.child(theme::icon(theme::Icon::Check, 13.0, theme::ACCENT))
                }),
        );
    }
    div()
        .absolute()
        .inset_0()
        .child(div().absolute().inset_0().occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_dismiss(this, cx);
                cx.notify();
            }),
        ))
        .child(panel)
        .into_any_element()
}
