use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px, relative};

use crate::boxes::domain::Screen;
use crate::settings::domain as prefs;
use crate::shared::theme::{self};
use crate::shared::ui::{self, path_field};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::{t, tf};

use super::*;
pub fn unlock(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let busy = app.op_kind.is_some();
    let key = app.unlock_key();
    let wait = app.prefs.wait(&key, prefs::now());
    let p = theme::palette();
    let path_state = app.fields["unlock_path"].clone();
    let pw_state = app.fields["unlock_password"].clone();
    let keyfile_state = app.fields["unlock_keyfile"].clone();
    let code_state = app.fields["unlock_code"].clone();
    let scroll_handle = ui::scroll_handle("unlock-scroll", window, cx);

    let submit = if busy {
        ui::busy_primary("unlock-submit", t("Unlocking…"))
    } else if wait > 0 {
        ui::busy_primary("unlock-submit", tf("wait {wait} s", &[("wait", &wait)]))
    } else {
        ui::button(
            "unlock-submit",
            t("Unlock"),
            Some(theme::Icon::LockKeyholeOpen),
            ui::Kind::Primary,
            true,
            cx.listener(|this, _, _, cx| this.unlock(cx)),
        )
        .w_full()
    };
    let key_hint = chrome::field_hint(&keyfile_state, "keyfile (if this box uses one)", window, cx);
    let code_hint = chrome::field_hint(
        &code_state,
        "recovery code (when the password is gone)",
        window,
        cx,
    );
    let fields = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(if compact { 12.0 } else { 22.0 }))
        .when(busy, |d| d.opacity(0.6))
        .child(path_field(
            &path_state,
            busy,
            cx.listener(|this, _, _, cx| this.pick_box_file(cx)),
        ))
        .child(secret_row(&pw_state, "unlock_password", busy, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(path_field(
                    &keyfile_state,
                    busy,
                    cx.listener(|this, _, _, cx| this.pick_keyfile("unlock_keyfile", cx)),
                ))
                .children(key_hint),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(secret_row(&code_state, "unlock_code", busy, cx))
                .children(code_hint),
        );
    let card = ui::card(
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(if compact { 20.0 } else { 38.0 }))
            .child(fields)
            .child(submit),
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
                .child(div().h(px(3.0)))
                .child(card)
                .child(div().h(px(12.0)))
                .child(link(
                    "unlock-create",
                    t("Create a new box"),
                    cx.listener(|this, _, _, cx| {
                        this.screen = Screen::Welcome;
                        cx.notify();
                    }),
                )),
        );

    div()
        .relative()
        .size_full()
        .bg(p.paper)
        .child(
            div()
                .id("unlock-scroll")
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
            "unlock",
            &scroll_handle,
            ui::page_rail(if compact { 14.0 } else { 20.0 }),
            compact,
            window,
            cx,
        ))
        .into_any_element()
}
