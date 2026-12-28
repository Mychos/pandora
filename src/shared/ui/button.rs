use super::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, ElementId, InteractiveElement, ParentElement, Rgba, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::shared::theme::{self, Icon};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Quiet,
    Danger,
}
pub(crate) fn actionable(el: Stateful<Div>, label: SharedString, enabled: bool) -> Stateful<Div> {
    let el = el
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_disabled(!enabled);
    if enabled {
        el.focusable().tab_stop(true).ring()
    } else {
        el
    }
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<Icon>,
    kind: Kind,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id = id.into();
    let label: SharedString = label.into();
    let p = theme::palette();
    let (bg, fg, hover, active) = match kind {
        Kind::Primary => (
            theme::ACCENT,
            theme::rgb(0xffffff),
            p.accent_dim,
            p.accent_deep,
        ),
        Kind::Secondary => (p.elev, p.text, p.hover, p.accent_dim),
        Kind::Quiet => (p.panel, p.muted, p.hover, p.accent_dim),
        Kind::Danger => (
            p.error,
            p.paper,
            theme::mix(p.error, p.text, 0.15),
            theme::mix(p.error, p.paper, 0.2),
        ),
    };
    let mut el = div()
        .id(id)
        .h(px(grow_target(40.0)))
        .px(px(if compact() { 10.0 } else { 14.0 }))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .rounded(px(6.0))
        .bg(bg)
        .when(kind == Kind::Secondary, |d| {
            d.border_1().border_color(p.hair)
        })
        .text_color(fg)
        .text_size(px(15.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(active))
        .whitespace_nowrap();
    let label_left = if kind == Kind::Primary || label.as_ref() == "Export CSV" {
        1.0
    } else {
        0.0
    };
    el = el.child(span_label(label.clone(), fg, label_left));
    if let Some(ic) = icon_name {
        let mark = if kind == Kind::Secondary { p.muted } else { fg };
        el = el.child(
            div()
                .relative()
                .top(px(1.0))
                .child(theme::button_icon(ic, mark)),
        );
    }
    let el = if enabled {
        el.on_click(move |event, window, cx| {
            on_click(event, window, cx);
            restore_later(window, cx);
        })
    } else {
        el.cursor_default().opacity(0.5)
    };
    actionable(el, label.clone(), enabled).when(enabled, |el| el.tooltip(tip(label)))
}

fn span_label(label: SharedString, color: Rgba, left: f32) -> Div {
    div()
        .relative()
        .left(px(left))
        .min_w(px(0.0))
        .text_color(color)
        .child(label)
}

pub fn busy_primary(id: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    use gpui_kit::component::{Sizable, spinner::Spinner};
    let label = label.into();
    let fg = theme::rgb(0xffffff);
    let el = div()
        .id(id)
        .w_full()
        .h(px(grow_target(40.0)))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .rounded(px(6.0))
        .bg(theme::ACCENT)
        .text_size(px(15.0))
        .child(Spinner::new().with_size(px(15.0)).color(fg.into()))
        .child(span_label(label.clone(), fg, 1.0));
    actionable(el, label, false)
}
