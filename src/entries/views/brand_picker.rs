use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;
pub fn brand_picker(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if !app.brand_picker {
        return None;
    }
    let p = theme::palette();
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let Some(id) = app.boxes.selected() else {
        app.brand_picker = false;
        return None;
    };
    let current = app
        .boxes
        .session
        .as_ref()
        .and_then(|s| s.vault.logins.iter().find(|l| l.id == id))
        .and_then(|l| l.icon.clone());
    let available = if compact {
        (window.viewport_size().width.as_f32() - 2.0 * theme::page(true)).max(120.0)
    } else {
        354.0
    };
    let target = if compact { 44.0 } else { 34.0 };
    let total = 1 + theme::Brand::ALL.len();
    let cols = (((available + 6.0) / (target + 6.0)).floor() as usize).clamp(1, total);
    let cell = ((available - 6.0 * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(28.0);
    let gap = if cols > 1 {
        ((available - cell * cols as f32) / (cols as f32 - 1.0)).max(0.0)
    } else {
        0.0
    };
    let glyph = if compact { 18.0 } else { 17.0 };
    let mut cells: Vec<AnyElement> = Vec::new();
    let clear_selected = current.is_none();
    let clear_id = id.clone();
    cells.push(
        div()
            .id("brand-clear")
            .debug_selector(|| "brand-clear".to_owned())
            .w(px(cell))
            .h(px(cell))
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .rounded(px(6.0))
            .border_1()
            .border_color(if clear_selected { ACCENT } else { p.hair })
            .bg(if clear_selected { p.accent_dim } else { p.elev })
            .hover(move |s| {
                s.bg(if clear_selected {
                    p.accent_dim
                } else {
                    p.hover
                })
            })
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(t("default — kind icon / URL auto-suggest"))
            .aria_selected(clear_selected)
            .tooltip(ui::tip(t("default — kind icon / URL auto-suggest")))
            .focusable()
            .tab_stop(true)
            .ring()
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(s) = this.boxes.session.as_mut()
                    && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == clear_id)
                {
                    l.icon = None;
                    s.commit(&clear_id);
                }
                this.brand_picker = false;
                ui::restore_later(window, cx);
                cx.notify();
            }))
            .child(theme::icon(Icon::Key, glyph, p.text))
            .into_any_element(),
    );
    for brand in theme::Brand::ALL {
        let pick_id = id.clone();
        let selected = current.as_deref() == Some(brand.slug());
        let debug_brand = brand.slug();
        cells.push(
            div()
                .id(ElementId::Name(format!("brand-{}", brand.slug()).into()))
                .debug_selector(move || format!("brand-{debug_brand}"))
                .w(px(cell))
                .h(px(cell))
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .rounded(px(6.0))
                .border_1()
                .border_color(if selected { ACCENT } else { p.hair })
                .bg(if selected { p.accent_dim } else { p.elev })
                .hover(move |s| s.bg(if selected { p.accent_dim } else { p.hover }))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(brand.label().to_owned())
                .aria_selected(selected)
                .tooltip(ui::tip(brand.label().to_owned()))
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(s) = this.boxes.session.as_mut()
                        && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == pick_id)
                    {
                        l.icon = Some(brand.slug().to_owned());
                        s.commit(&pick_id);
                    }
                    this.brand_picker = false;
                    ui::restore_later(window, cx);
                    cx.notify();
                }))
                .child(theme::brand_img(brand, glyph, p.text))
                .into_any_element(),
        );
    }
    let mut grid = div()
        .id("brand-grid")
        .debug_selector(|| "brand-grid".to_owned())
        .flex()
        .flex_col()
        .gap(px(gap))
        .w_full();
    while !cells.is_empty() {
        let take = cols.min(cells.len());
        let mut row = div().flex().gap(px(gap)).w_full();
        for cell in cells.drain(..take) {
            row = row.child(cell);
        }
        grid = grid.child(row);
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            "PLATFORM ICON",
            cx.listener(|this, _, _, cx| {
                this.brand_picker = false;
                cx.notify();
            }),
        ))
        .child(grid);
    Some(ui::overlay(
        "brand-picker",
        t("PLATFORM ICON"),
        window,
        cx.listener(|this, _, _, cx| {
            this.brand_picker = false;
            cx.notify();
        }),
        354.0,
        body.into_any_element(),
    ))
}
