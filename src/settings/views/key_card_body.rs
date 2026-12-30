use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use super::*;
use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::{App, OpKind};
pub(crate) fn key_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let busy = matches!(&app.op_kind, Some(OpKind::EnrolKey));
    let present = app.yubikey.unwrap_or(false);
    let password = app.fields["key_password"].clone();
    let keyfile = app.fields["key_keyfile"].clone();
    let keyfile_required = app
        .boxes
        .session
        .as_ref()
        .and_then(|s| s.creds.needs_keyfile());
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .when(busy, |d| d.opacity(0.6))
        .child(secret_row(
            &password,
            "key_password",
            t("master password"),
            cx,
        ))
        .when(keyfile_required != Some(false), |d| {
            d.child(ui::credential_field(&keyfile, busy))
        })
        .child(ui::hint(if present {
            t("a key is plugged in — press Enrol and touch it when it blinks").to_owned()
        } else {
            t("no key is plugged in").to_owned()
        }))
        .child(ui::hint(t(
            "this adds a second factor: the box then needs the password and the key, on every device. Lose the key and the box is lost — there is no reset",
        )))
        .child(
            ui::button(
                "key-enrol",
                if busy { t("Working…") } else { t("Enrol this key") },
                Some(Icon::Fingerprint),
                ui::Kind::Primary,
                !busy,
                cx.listener(|this, _, _, cx| this.enrol_key(true, cx)),
            )
            .w_full(),
        )
        .child(
            ui::button(
                "key-remove",
                t("Stop using it"),
                None,
                ui::Kind::Secondary,
                !busy,
                cx.listener(|this, _, _, cx| this.enrol_key(false, cx)),
            )
            .w_full(),
        )
        .into_any_element()
}
