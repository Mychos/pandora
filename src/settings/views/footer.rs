use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::settings::domain as prefs;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn footer(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let version = env!("CARGO_PKG_VERSION");
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::icon_button(
            "settings-lock",
            Icon::LockKeyhole,
            p.error,
            15.0,
            28.0,
            true,
            "Lock now",
            cx.listener(|this, _, _, cx| this.lock(cx)),
        ))
        .child(div().pt(px(11.0)).child(ui::hint(t(
            "the key lives in memory while unlocked — disable hibernation if disk dumps worry you",
        ))))
        .child(div().pt(px(2.0)).child(ui::hint(tf(
            "Pandora v{version} — one encrypted file, no server",
            &[("version", &version)],
        ))))
        .child(
            div()
                .pt(px(4.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    ui::button(
                        "update-now",
                        t("Check for updates"),
                        None,
                        ui::Kind::Secondary,
                        true,
                        cx.listener(|this, _, _, cx| this.check_update(cx)),
                    )
                    .h(px(32.0)),
                )
                .when(!crate::update::status(&app.update).is_empty(), |d| {
                    d.child(ui::hint(crate::update::status(&app.update)))
                }),
        )
        .child(div().pt(px(8.0)).child(ui::checkbox(
            "update-check",
            app.prefs.update_check,
            t("check for new versions on launch"),
            cx.listener(|this, _, _, cx| {
                this.prefs.update_check = !this.prefs.update_check;
                prefs::save_async(&this.prefs);
                cx.notify();
            }),
        )))
        .child(div().pt(px(19.0)).child(ui::checkbox(
            "breach-check-settings",
            app.prefs.breach_check,
            t("check passwords against public breaches"),
            cx.listener(|this, _, _, cx| {
                this.prefs.breach_check = !this.prefs.breach_check;
                if !this.prefs.breach_check {
                    this.breach.clear();
                }
                prefs::save_async(&this.prefs);
                cx.notify();
            }),
        )))
        .into_any_element()
}
