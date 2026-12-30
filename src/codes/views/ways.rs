use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::App;

pub fn ways_modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    if !app.show_qr {
        return None;
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("Read a QR"),
            cx.listener(|this, _, _, cx| {
                this.show_qr = false;
                cx.notify();
            }),
        ))
        .child(
            ui::button(
                "qr-clipboard",
                t("From the clipboard"),
                Some(Icon::Copy),
                ui::Kind::Secondary,
                app.qr_rx.is_none(),
                cx.listener(|this, _, _, cx| this.grab_code(cx)),
            )
            .w_full(),
        )
        .child(
            ui::button(
                "qr-file",
                t("From an image…"),
                Some(Icon::QrCode),
                ui::Kind::Secondary,
                app.pick_rx.is_none() && app.qr_rx.is_none(),
                cx.listener(|this, _, _, cx| this.scan_code(cx)),
            )
            .w_full(),
        );
    Some(ui::overlay(
        "qr-ways",
        t("Read a QR"),
        window,
        cx.listener(|this, _, _, cx| {
            this.show_qr = false;
            cx.notify();
        }),
        300.0,
        body.into_any_element(),
    ))
}
