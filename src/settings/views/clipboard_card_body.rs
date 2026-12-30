use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use super::*;
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn clipboard_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let value = app.prefs.clip_clear;
    div().flex().flex_col().gap(px(10.0))
        .child(app_slider(app, "clip", tf("{n} s", &[("n", &value)]), cx))
        .child(ui::hint(t("0 s never takes a copy back. Otherwise a copied password is wiped from the system clipboard once the countdown runs out, and as soon as a box locks — whatever you copied afterwards is left alone")))
        .into_any_element()
}
