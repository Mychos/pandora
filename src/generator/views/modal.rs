use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub fn modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    app.generator.entry.clone()?;
    let p = theme::palette();
    let empty = app.generator.recipe.classes().is_empty();
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(ui::dialog_header(
            t("Generate"),
            cx.listener(|this, _, _, cx| {
                this.generator.entry = None;
                cx.notify();
            }),
        ))
        .child(recipe_controls(app, cx));
    let body = if empty {
        body.child(ui::text(
            t("pick at least one character set"),
            15.0,
            p.muted,
        ))
    } else {
        body.child(
            ui::button(
                "entry-generate",
                t("Generate"),
                Some(theme::Icon::Dices),
                ui::Kind::Primary,
                true,
                cx.listener(|this, _, window, cx| this.apply_generated(window, cx)),
            )
            .w_full(),
        )
    };
    Some(ui::overlay(
        "entry-generate",
        t("Generate"),
        window,
        cx.listener(|this, _, _, cx| {
            this.generator.entry = None;
            cx.notify();
        }),
        300.0,
        body.into_any_element(),
    ))
}
