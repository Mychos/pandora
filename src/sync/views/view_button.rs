use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub(crate) fn view_button(
    app: &App,
    id: &'static str,
    brand: Option<theme::Brand>,
    icon: theme::Icon,
    name: &str,
    on: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let p = theme::palette();
    let tint = if on { p.text } else { p.muted };
    let glyph = ui::grow(14.0);
    let mark: AnyElement = if let Some(brand) = brand {
        theme::brand_img(brand, glyph, tint).into_any_element()
    } else {
        theme::icon(icon, glyph, tint).into_any_element()
    };
    let side = ui::target();
    let _ = app;
    div()
        .id(id)
        .w(px(side))
        .h(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(if on { p.accent_dim } else { p.elev })
        .cursor_pointer()
        .hover(|s| s.bg(if on { p.accent_dim } else { p.hover }))
        .role(gpui::Role::Tab)
        .aria_label(name.to_owned())
        .aria_selected(on)
        .tooltip(ui::tip(name.to_owned()))
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(on_click)
        .child(mark)
        .into_any_element()
}
