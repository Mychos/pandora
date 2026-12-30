use gpui::InteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::now_secs;

use crate::boxes::domain::{Confirm, StatusKind};
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
pub fn modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    let id = {
        let s = app.boxes.session.as_ref()?;
        if s.show_new {
            return None;
        }
        s.selected.clone()?
    };
    let now = now_secs();
    app.ensure_codes(now);
    let row = app
        .codes_cache
        .as_ref()?
        .rows
        .iter()
        .find(|row| row.id.as_str() == id)?;
    let p = theme::palette();
    let name_state = app.fields["otp_name"].clone();
    let secret_state = app.fields["otp_secret"].clone();
    let masked = secret_state.read(cx).presentation().is_masked();
    let secret_target = secret_state.clone();
    let id_copy = id.clone();
    let id_del = id.clone();
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let shift = if compact { 0.0 } else { 7.0 };
    let code_block: AnyElement = match &row.code {
        Some((code, countdown)) => div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(ui::mono(
                code.clone(),
                22.0,
                if row.left <= TICK_FADE {
                    p.faint
                } else {
                    p.text
                },
            ))
            .child(ui::text(countdown.clone(), 12.5, p.faint))
            .child(div().flex_1())
            .child(
                ui::icon_button(
                    "otp-copy",
                    Icon::Copy,
                    p.muted,
                    15.0,
                    28.0,
                    true,
                    "Copy code",
                    cx.listener(move |this, _, _, cx| this.copy_code(&id_copy, cx)),
                )
                .debug_selector(|| "otp-copy".to_owned())
                .mr(px(-shift)),
            )
            .into_any_element(),
        None => ui::hint(t("Invalid TOTP secret or URI")).into_any_element(),
    };
    let side = if compact { 44.0 } else { 28.0 };
    let glyph = if compact { 18.0 } else { 15.0 };
    let close = ui::icon_button(
        "otp-close",
        Icon::X,
        p.muted,
        glyph,
        side,
        true,
        t("close"),
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.selected = None;
            }
            cx.notify();
        }),
    )
    .debug_selector(|| "otp-close".to_owned());
    let close = if compact { close } else { close.mr(px(-10.0)) };
    let otp_icon = theme::icon(
        Icon::RefreshCw,
        15.0,
        theme::tag_color(pandora_core::vault::model::Kind::Otp),
    );
    let header: AnyElement = if compact {
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w_full()
                    .child(otp_icon)
                    .child(div().flex_1())
                    .child(close),
            )
            .child(div().h(px(8.0)))
            .child(ui::record_field(&name_state, false))
            .into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(otp_icon)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(ui::record_field(&name_state, false)),
            )
            .child(close)
            .into_any_element()
    };
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(header)
        .child(ui::label(t("Secret")))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::record_field(&secret_state, false)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .mr(px(-shift))
                        .child(ui::icon_button(
                            "otp-reveal",
                            if masked { Icon::Eye } else { Icon::EyeOff },
                            p.muted,
                            15.0,
                            28.0,
                            true,
                            if masked { "Show secret" } else { "Hide secret" },
                            move |_, window, cx| {
                                secret_target
                                    .update(cx, |state, cx| state.toggle_masked(window, cx));
                            },
                        ))
                        .child(
                            ui::icon_button(
                                "otp-copy-secret",
                                Icon::Copy,
                                p.muted,
                                15.0,
                                28.0,
                                true,
                                "Copy secret",
                                cx.listener(|this, _, _, cx| {
                                    let val = this.field_value("otp_secret", cx);
                                    this.copy_text(&val, cx);
                                    this.set_status("Copied to clipboard", StatusKind::Saved);
                                    cx.notify();
                                }),
                            )
                            .debug_selector(|| "otp-copy-secret".to_owned()),
                        ),
                ),
        )
        .child(div().h(px(4.0)))
        .child(code_block)
        .child(
            div().flex().items_center().justify_end().pt(px(4.0)).child(
                ui::icon_button(
                    "otp-delete",
                    Icon::Trash,
                    p.error,
                    16.0,
                    28.0,
                    true,
                    "Delete code",
                    cx.listener(move |this, _, _, cx| {
                        this.confirm = Some(Confirm::Entry(id_del.clone()));
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.selected = None;
                        }
                        cx.notify();
                    }),
                )
                .debug_selector(|| "otp-delete".to_owned())
                .mr(px(-shift)),
            ),
        );
    Some(ui::overlay(
        "otp-modal",
        row.name.clone(),
        window,
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.selected = None;
            }
            cx.notify();
        }),
        360.0,
        body.into_any_element(),
    ))
}
