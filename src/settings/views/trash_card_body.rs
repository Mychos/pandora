use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};

use super::*;
use crate::boxes::domain::Confirm;
use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn trash_card_body(
    _app: &mut App,
    trashed: usize,
    window: &Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let compact = crate::shared::ui::compact();
    let review = ui::button(
        "trash-review",
        t("Review the trash"),
        Some(Icon::Trash),
        ui::Kind::Secondary,
        true,
        cx.listener(|this, _, _, cx| {
            this.show_trash = true;
            cx.notify();
        }),
    );
    let empty = ui::button(
        "trash-empty",
        t("Empty the trash"),
        Some(Icon::Trash),
        ui::Kind::Secondary,
        trashed > 0,
        cx.listener(|this, _, _, cx| {
            this.confirm = Some(Confirm::EmptyTrash);
            cx.notify();
        }),
    );
    let actions = if compact {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w_full()
            .child(review.w_full())
            .when(trashed > 0, |d| d.child(empty.w_full()))
    } else {
        div()
            .flex()
            .gap(px(8.0))
            .w_full()
            .child(review.flex_1())
            .child(empty.flex_1())
    };
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(kv(
            "deleted",
            tf("{count} records", &[("count", &trashed)]),
            compact,
            window,
        ))
        .child(ui::hint(t("a deleted record waits here until the trash is emptied — it is part of the box, and travels with it")))
        .child(actions)
        .into_any_element()
}
