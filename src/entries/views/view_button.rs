use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
use crate::shared::ui::{self, Ring as _};

pub(super) fn view_button(
    id: &'static str,
    icon: Icon,
    label: &str,
    on: bool,
    compact: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let p = theme::palette();
    let color = if on { p.text } else { p.muted };
    let side = if compact { 48.0 } else { 28.0 };
    let glyph = if compact { 18.0 } else { 14.0 };
    div()
        .id(id)
        .w(px(side))
        .h(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(if on { p.accent_dim } else { p.elev })
        .hover(move |s| s.bg(if on { p.accent_deep } else { p.hover }))
        .cursor_pointer()
        .role(gpui::Role::Tab)
        .aria_label(label.to_owned())
        .aria_selected(on)
        .tooltip(ui::tip(label.to_owned()))
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(on_click)
        .child(theme::icon(icon, glyph, color))
        .into_any_element()
}
