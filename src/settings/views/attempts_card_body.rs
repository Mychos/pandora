use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use super::*;
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn attempts_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let attempts = app.prefs.max_attempts;
    let retry = app.prefs.retry_delay;
    div().flex().flex_col().gap(px(10.0))
        .child(app_slider(app, "attempts", tf("{n} attempts", &[("n", &attempts)]), cx))
        .child(app_slider(app, "retry", tf("{n} s", &[("n", &retry)]), cx))
        .child(ui::hint(t("0 attempts never refuses a box. Once the limit is reached the box waits, then the count starts over; an unlock that works forgets the failures. The limit is for every box, the count is kept per box file, on this machine.")))
        .into_any_element()
}
