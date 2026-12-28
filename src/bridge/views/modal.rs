use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme;
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

pub fn modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    let caller = app.bridge.asking()?.to_owned();
    let p = theme::palette();
    let remember = app.bridge.remember;
    let (label, detail) = crate::bridge::domain::browser(&caller);
    let detail_none = detail.is_none();
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("Browser"),
            cx.listener(|this, _, _, cx| this.resolve_bridge(false, false, cx)),
        ))
        .child(ui::mono(caller.clone(), 13.0, p.text))
        .when_some(detail, |d, detail| d.child(ui::hint(label.clone() + " · " + &detail)))
        .when(detail_none, |d| d.child(ui::hint(label.clone())))
        .child(ui::hint(t(
            "Whatever the browser called it. Allow it and it can read the box you have open: a site's entries, and one password after you pick one.",
        )))
        .child(div().h(px(4.0)))
        .child(ui::checkbox(
            "bridge-remember",
            remember,
            t("Remember this browser"),
            cx.listener(|this, _, _, cx| {
                this.bridge.remember = !this.bridge.remember;
                cx.notify();
            }),
        ))
        .child(div().h(px(4.0)))
        .child({
            let allow = ui::button(
                "bridge-allow",
                t("Allow"),
                None,
                ui::Kind::Primary,
                true,
                cx.listener(move |this, _, _, cx| this.resolve_bridge(true, remember, cx)),
            )
            .debug_selector(|| "bridge-allow".to_owned());
            let deny = ui::button(
                "bridge-deny",
                t("Deny"),
                None,
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| this.resolve_bridge(false, false, cx)),
            )
            .debug_selector(|| "bridge-deny".to_owned());
            if ui::compact() {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .w_full()
                    .child(allow.w_full())
                    .child(deny.w_full())
            } else {
                div()
                    .flex()
                    .gap(px(8.0))
                    .w_full()
                    .child(allow.flex_1())
                    .child(deny.flex_1())
            }
        });
    Some(ui::overlay(
        "bridge-approval",
        t("Browser"),
        window,
        cx.listener(|this, _, _, cx| this.resolve_bridge(false, false, cx)),
        380.0,
        body.into_any_element(),
    ))
}
