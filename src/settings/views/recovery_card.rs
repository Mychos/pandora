use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn recovery_card(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let has = app
        .boxes
        .session
        .as_ref()
        .is_some_and(|s| s.creds.recovery.is_some());
    if let Some(code) = app.auth.code_shown.clone() {
        let text = code.to_string();
        let copy_text = text.clone();
        let copy = ui::button(
            "recovery-copy",
            t("Copy it"),
            Some(Icon::Copy),
            ui::Kind::Primary,
            true,
            cx.listener(move |this, _, _, cx| {
                this.copy_text(&copy_text, cx);
                cx.notify();
            }),
        );
        let done = ui::button(
            "recovery-done",
            t("I wrote it down"),
            None,
            ui::Kind::Secondary,
            true,
            cx.listener(|this, _, _, cx| {
                this.auth.code_shown = None;
                cx.notify();
            }),
        );
        let actions = if crate::shared::ui::compact() {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w_full()
                .child(copy.w_full())
                .child(done.w_full())
        } else {
            div().flex().gap(px(8.0)).child(copy).child(done)
        };
        return div().flex().flex_col().gap(px(8.0))
            .child(ui::hint(t("a printed code opens this box when the master password is gone — write it down and keep it away from the box")))
            .child(ui::mono(text, 15.0, p.text))
            .child(ui::hint(t("this is the only time it is shown — copy it now")))
            .child(actions)
            .into_any_element();
    }
    let label = if has {
        t("Make a new code (the old one stops working)")
    } else {
        t("Make a recovery code")
    };
    let busy = app.recovery_busy;
    let make = if busy {
        ui::busy_primary("recovery-make", t("Making the recovery code…"))
    } else {
        ui::button(
            "recovery-make",
            label,
            Some(Icon::Key),
            ui::Kind::Secondary,
            true,
            cx.listener(|this, _, _, cx| this.make_recovery(cx)),
        )
        .w_full()
    };
    div().flex().flex_col().gap(px(8.0))
        .child(ui::hint(t("a printed code opens this box when the master password is gone — write it down and keep it away from the box")))
        .child(make)
        .when(has, |d| d.child(ui::hint(t("making a new code stops the old one"))))
        .into_any_element()
}
