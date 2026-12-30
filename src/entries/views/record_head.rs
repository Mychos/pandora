use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

#[allow(clippy::too_many_arguments)]
pub(super) fn record_head(
    app: &mut App,
    _window: &mut Window,
    cx: &mut Context<App>,
    id: &str,
    kind: pandora_core::vault::model::Kind,
    brand: Option<theme::Brand>,
    name_state: &gpui::Entity<gpui_kit::component::input::InputState>,
    modal: bool,
) -> AnyElement {
    let p = theme::palette();
    let compact = crate::shared::ui::compact();
    let tint = theme::tag_color(kind);
    let glyph_size = if compact { 22.0 } else { 20.0 };
    let glyph: AnyElement = if let Some(b) = brand {
        theme::brand_img(b, glyph_size, tint).into_any_element()
    } else {
        theme::icon(theme::kind_icon(kind), glyph_size, tint).into_any_element()
    };
    let side = if compact { 48.0 } else { 32.0 };
    let icon_btn = div()
        .id("entry-icon")
        .debug_selector(|| "entry-icon".to_owned())
        .relative()
        .w(px(side))
        .h(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(p.elev)
        .hover(|s| s.bg(p.hover))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label(t("choose icon"))
        .tooltip(ui::tip(t("choose icon")))
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(cx.listener(|this, _, window, cx| {
            this.brand_picker = true;
            ui::restore_later(window, cx);
            cx.notify();
        }))
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(glyph),
        );
    let close = ui::icon_button(
        "entry-close",
        Icon::X,
        p.muted,
        15.0,
        ui::target(),
        true,
        t("close"),
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.discard_drafts();
                s.selected = None;
            }
            cx.notify();
        }),
    )
    .debug_selector(|| "entry-close".to_owned());
    let close = if compact { close } else { close.mr(px(-10.0)) };
    let _ = id;
    let hidden = app.list_hidden;
    if compact {
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(icon_btn)
                    .child(div().flex_1())
                    .when(modal, |d| d.child(close)),
            )
            .child(div().h(px(8.0)))
            .child(ui::record_field(name_state, false))
            .into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(icon_btn)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(ui::record_field(name_state, false)),
            )
            .when(!modal, |d| {
                use crate::shared::i18n::{Lang, lang};
                let label = match (lang(), hidden) {
                    (Lang::Es, true) => "Mostrar lista",
                    (Lang::Es, false) => "Ocultar lista",
                    (Lang::Fr, true) => "Afficher la liste",
                    (Lang::Fr, false) => "Masquer la liste",
                    (_, true) => "Show list",
                    (_, false) => "Hide list",
                };
                d.child(
                    ui::icon_button(
                        "toggle-login-list",
                        if hidden { Icon::List } else { Icon::Back },
                        p.muted,
                        16.0,
                        side,
                        true,
                        label,
                        cx.listener(|this, _, _, cx| {
                            this.list_hidden = !this.list_hidden;
                            cx.notify();
                        }),
                    )
                    .debug_selector(|| "toggle-login-list".to_owned()),
                )
            })
            .when(modal, |d| d.child(close))
            .into_any_element()
    }
}
