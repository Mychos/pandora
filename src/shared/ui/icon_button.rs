use super::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnimationExt as _, IntoElement as _};
use gpui::{
    App, ClickEvent, Div, ElementId, InteractiveElement, MouseButton, ParentElement, Rgba,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, size,
};

use crate::shared::theme::{self, ACCENT, Icon};
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    id: impl Into<ElementId>,
    icon_name: Icon,
    color: Rgba,
    glyph: f32,
    side: f32,
    enabled: bool,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    icon_button_shift(
        id, icon_name, color, glyph, side, enabled, label, 0.0, on_click,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn icon_button_shift(
    id: impl Into<ElementId>,
    icon_name: Icon,
    color: Rgba,
    glyph: f32,
    side: f32,
    enabled: bool,
    label: impl Into<SharedString>,
    dy: f32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id = id.into();
    let label: SharedString = label.into();
    let p = theme::palette();
    let glyph = crate::shared::ui::grow(glyph);
    let side = crate::shared::ui::grow_target(side);
    // Rasterize at the displayed size. Only the button uses the full hit area.
    let glyph = glyph.min(side - 2.0).max(1.0);
    let icon_id = id.clone();
    let transform = move |s| {
        gpui::Transformation::scale(size(s, s)).with_translation(gpui::point(px(0.0), px(dy)))
    };
    let icon = theme::icon_svg(icon_name, glyph)
        .text_color(color)
        .with_transformation(transform(1.0));
    let icon = if icon_name == Icon::Check {
        icon.with_animation(
            (id.clone(), "confirm"),
            gpui::Animation::new(std::time::Duration::from_millis(230)),
            move |icon, t| icon.with_transformation(transform(0.35 + 0.65 * motion::pop(t))),
        )
        .into_any_element()
    } else {
        icon.id((icon_id, "icon"))
            .when(enabled, move |icon| {
                icon.group_hover("icon-button", move |s| s.text_color(p.text))
                    .group_active("icon-button", |s| s.text_color(ACCENT))
            })
            .into_any_element()
    };
    let el = div()
        .id(id)
        .group("icon-button")
        .w(px(side))
        .h(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .child(icon)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    let el = if enabled {
        el.cursor_pointer().on_click(move |event, window, cx| {
            on_click(event, window, cx);
            restore_later(window, cx);
        })
    } else {
        el.cursor_default().opacity(0.4)
    };
    actionable(el, label.clone(), enabled).tooltip(tip(label))
}
