use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px, relative};

use crate::boxes::domain::Screen;
use crate::shared::theme::{self, ACCENT};
use crate::shared::ui::{self, path_field};
use crate::shell::views::state::{App, OpKind};
use pandora_core::shared::i18n::t;

use super::*;
pub fn welcome(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let busy = matches!(&app.op_kind, Some(OpKind::Create));
    let p = theme::palette();
    let scroll_handle = ui::scroll_handle("welcome-scroll", window, cx);
    let name_state = app.fields["welcome_name"].clone();
    let path_state = app.fields["welcome_path"].clone();
    let pw_state = app.fields["welcome_password"].clone();
    let confirm_state = app.fields["welcome_confirm"].clone();
    let keyfile_state = app.fields["welcome_keyfile"].clone();

    let meter: Option<AnyElement> = {
        let password = pw_state.read(cx).value();
        if password.is_empty() {
            None
        } else {
            use pandora_core::vault::crypto::{Strength, strength};
            let s = strength(&password);
            let (level, color) = match s {
                Strength::Weak => (1.0, p.error),
                Strength::Fair => (2.0, p.ok),
                Strength::Strong => (3.0, ACCENT),
            };
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .mt(px(8.0))
                    .w_full()
                    .child(
                        div().w_full().h(px(4.0)).rounded(px(2.0)).bg(p.hair).child(
                            div()
                                .h_full()
                                .w(relative(level / 3.0))
                                .rounded(px(2.0))
                                .bg(color),
                        ),
                    )
                    .child(ui::text(t(s.label()), 12.5, color))
                    .into_any_element(),
            )
        }
    };

    let key_hint = chrome::field_hint(&keyfile_state, "keyfile (optional)", window, cx);
    let password_hint = chrome::field_hint(&pw_state, "master password (min 12)", window, cx);
    let fields = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(0.0))
        .when(busy, |d| d.opacity(0.6))
        .child(ui::field_sized(&name_state, busy, 35.0, 11.0, false))
        .child(div().h(px(if compact { 12.0 } else { 22.0 })))
        .child(path_field(
            &path_state,
            busy,
            cx.listener(|this, _, _, cx| {
                this.pick_save_path("welcome_path", cx);
            }),
        ))
        .child(div().h(px(if compact { 12.0 } else { 22.0 })))
        .child(secret_row(&pw_state, "welcome_password", busy, cx))
        .children(password_hint.map(|d| d.pt(px(4.0))))
        .child(div().h(px(10.0)))
        .child(secret_row(&confirm_state, "welcome_confirm", busy, cx))
        .child(div().h(px(10.0)))
        .when_some(meter, |d, meter| d.child(meter))
        .child(div().h(px(20.0)))
        .child(path_field(
            &keyfile_state,
            busy,
            cx.listener(|this, _, _, cx| {
                this.pick_keyfile("welcome_keyfile", cx);
            }),
        ))
        .children(key_hint.map(|d| d.pt(px(4.0))));
    let card = ui::card(
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(if compact { 20.0 } else { 36.0 }))
            .child(fields)
            .child(if busy {
                ui::busy_primary("welcome-create", t("Creating box…"))
            } else {
                ui::button(
                    "welcome-create",
                    t("Create box"),
                    None,
                    ui::Kind::Primary,
                    true,
                    cx.listener(|this, _, window, cx| this.create_vault(window, cx)),
                )
                .w_full()
            }),
    );
    let content = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(if compact { top(window) } else { 24.0 }))
        .pb(px(24.0))
        .child(
            div()
                .w_full()
                .max_w(px(440.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(wordmark(window))
                .child(div().h(px(2.0)))
                .child(card)
                .child(div().h(px(12.0)))
                .child(link(
                    "welcome-open",
                    t("I have a box file — open it"),
                    cx.listener(|this, _, _, cx| this.enter_unlock(cx)),
                ))
                .child(link(
                    "welcome-github",
                    t("Keep the box in a GitHub repo"),
                    cx.listener(|this, _, _, cx| {
                        this.screen = Screen::Sources;
                        this.side = crate::auth::domain::Side::Github;
                        if this.github_token.is_none() {
                            this.github_login(cx);
                        }
                        cx.notify();
                    }),
                )),
        );

    let p = theme::palette();
    div()
        .relative()
        .size_full()
        .bg(p.paper)
        .child(
            div()
                .id("welcome-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .when(!compact, |d| d.min_h(relative(1.0)).justify_center())
                        .pl(px(if compact { 14.0 } else { 20.0 }))
                        .pr(px(if compact { 14.0 } else { 20.0 }))
                        .child(content),
                ),
        )
        .child(ui::scrollbar(
            "welcome",
            &scroll_handle,
            ui::page_rail(if compact { 14.0 } else { 20.0 }),
            compact,
            window,
            cx,
        ))
        .into_any_element()
}
