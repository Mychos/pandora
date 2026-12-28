use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Tab;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

pub fn create_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    let s = app.boxes.session.as_ref()?;
    if !s.show_new || s.tab != Tab::Codes {
        return None;
    }
    let p = theme::palette();
    let name_state = app.fields["new_code_name"].clone();
    let secret_state = app.fields["new_code_secret"].clone();
    let masked = secret_state.read(cx).presentation().is_masked();
    let secret_target = secret_state.clone();
    let ready = app
        .code_draft
        .as_ref()
        .is_some_and(|(name, secret, _)| !name.trim().is_empty() && !secret.trim().is_empty());
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("New code"),
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.show_new = false;
                }
                cx.notify();
            }),
        ))
        .child(ui::record_field(&name_state, false))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::record_field(&secret_state, false)),
                )
                .child(ui::icon_button(
                    "new-code-reveal",
                    if masked { Icon::Eye } else { Icon::EyeOff },
                    p.muted,
                    15.0,
                    28.0,
                    true,
                    if masked { "Show secret" } else { "Hide secret" },
                    move |_, window, cx| {
                        secret_target.update(cx, |state, cx| state.toggle_masked(window, cx));
                    },
                )),
        )
        .child(div().h(px(4.0)))
        .child({
            let cancel = ui::button(
                "new-code-cancel",
                t("Cancel"),
                None,
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.show_new = false;
                    }
                    cx.notify();
                }),
            );
            let create = ui::button(
                "new-code-create",
                t("Create"),
                Some(Icon::Plus),
                ui::Kind::Primary,
                ready,
                cx.listener(|this, _, window, cx| this.create_code(window, cx)),
            );
            if ui::compact() {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .w_full()
                    .child(create.w_full())
                    .child(cancel.w_full())
            } else {
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(cancel)
                    .child(create)
            }
        });
    Some(ui::overlay(
        "new-code",
        t("New code"),
        window,
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.show_new = false;
            }
            cx.notify();
        }),
        360.0,
        body.into_any_element(),
    ))
}
