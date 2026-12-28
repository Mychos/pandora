use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{Lang, t};

use super::*;
use crate::settings::domain as prefs;
use crate::shared::theme::{self, ACCENT, Scheme};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
pub fn general_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if !app.prefs_open {
        return None;
    }
    let p = theme::palette();
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(ui::dialog_header(
            t("General settings"),
            cx.listener(|this, _, _, cx| {
                this.prefs_open = false;
                cx.notify();
            }),
        ))
        .child(ui::label(t("Appearance")))
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .w_full()
                .child(div().flex_1().child(scheme_tile(app, Scheme::Dark, cx)))
                .child(div().flex_1().child(scheme_tile(app, Scheme::Light, cx))),
        )
        .child(ui::label(t("Language")));
    for lang in Lang::ALL {
        let selected = app.prefs.lang == lang;
        body = body.child(
            div()
                .id(gpui::ElementId::Name(
                    format!("lang-{}", lang.name()).into(),
                ))
                .debug_selector(move || format!("lang-{}", lang.name()))
                .w_full()
                .h(px(36.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .rounded(px(6.0))
                .border_1()
                .border_color(if selected { ACCENT } else { p.hair })
                .bg(if selected { p.accent_dim } else { p.panel })
                .cursor_pointer()
                .hover(|s| s.bg(if selected { p.accent_dim } else { p.hover }))
                .role(gpui::Role::Button)
                .aria_label(lang.name())
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_lang(lang, cx);
                    this.refresh_placeholders(window, cx);
                }))
                .child(ui::text(lang.name(), 15.0, p.text)),
        );
    }
    body = body.child(ui::label(t("Privacy"))).child(ui::checkbox(
        "privacy-hide",
        app.prefs.hide_unfocused,
        t("Hide this window when it loses focus"),
        cx.listener(|this, _, _, cx| {
            this.prefs.hide_unfocused = !this.prefs.hide_unfocused;
            prefs::save_async(&this.prefs);
            cx.notify();
        }),
    ));
    #[cfg(not(target_os = "android"))]
    {
        body = body.child(ui::hint(t("this system cannot block captures")));
    }
    Some(ui::overlay(
        "general-settings",
        t("General settings"),
        window,
        cx.listener(|this, _, _, cx| {
            this.prefs_open = false;
            cx.notify();
        }),
        380.0,
        body.into_any_element(),
    ))
}
