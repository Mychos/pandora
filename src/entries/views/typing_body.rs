use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub(super) fn typing_body(
    app: &mut App,
    _window: &mut Window,
    cx: &mut Context<App>,
    id: &str,
) -> AnyElement {
    let _ = id;
    let seq_state = app.fields["autotype_sequence"].clone();
    let win_state = app.fields["autotype_window"].clone();
    let sequence = seq_state.read(cx).value().to_string();
    let error = pandora_core::shared::autotype::expand(
        &sequence,
        &pandora_core::shared::autotype::Values::default(),
    )
    .err();
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .flex_1()
        .child(ui::label(t("Types into another window")))
        .child(ui::field_mono(&seq_state, false))
        .when_some(error, |d, error| {
            d.child(crate::shared::ui::text(
                error,
                12.5,
                crate::shared::theme::palette().error,
            ))
        })
        .child(ui::label(t("Only when the focused window is")))
        .child(ui::record_field(&win_state, false))
        .child(ui::hint(t(
            "Ctrl+T types it into the focused window — install xdotool (X11) or wtype (Wayland)",
        )))
        .child(
            ui::button(
                "entry-autotype",
                t("Type into the focused window"),
                Some(Icon::Play),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| this.autotype_selected(cx)),
            )
            .w_full(),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(token_chip("{USERNAME}"))
                .child(token_chip("{PASSWORD}"))
                .child(token_chip("{OTP}"))
                .child(token_chip("{ENTER}"))
                .child(token_chip("{TAB}"))
                .child(token_chip("{WAIT 250}")),
        )
        .into_any_element()
}
