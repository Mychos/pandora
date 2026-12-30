use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use super::*;
use crate::boxes::domain::Confirm;
use crate::settings::domain as prefs;
use crate::shared::theme::{self, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
pub(crate) fn github_card_body(
    app: &mut App,
    remote: prefs::Remote,
    window: &Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let signed_in = app.github_token.is_some();
    let busy = app.github_busy;
    let compact = crate::shared::ui::compact();
    let status = if remote.sha.is_empty() {
        t("not sent to the repo yet").to_owned()
    } else {
        t("synced with the repo").to_owned()
    };
    let can_erase = signed_in && !busy && !remote.sha.is_empty();
    let pull = ui::button(
        "github-pull",
        t("Pull from GitHub"),
        Some(Icon::Download),
        ui::Kind::Secondary,
        signed_in && !busy,
        cx.listener(|this, _, _, cx| this.github_pull(cx)),
    );
    let push = ui::button(
        "github-push",
        t("Push to GitHub"),
        Some(Icon::Upload),
        ui::Kind::Secondary,
        signed_in && !busy,
        cx.listener(|this, _, _, cx| this.github_push(cx)),
    );
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(kv("repo", remote.repo.clone(), false, window))
        .child(kv("file", remote.file.clone(), false, window))
        .child(ui::hint(status))
        .when(!signed_in, |d| {
            d.child(ui::hint(t(
                "sign in to GitHub from the Sources screen to pull or push",
            )))
        })
        .child(if compact {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w_full()
                .child(pull.w_full())
                .child(push.w_full())
        } else {
            div()
                .flex()
                .gap(px(8.0))
                .w_full()
                .child(pull.flex_1())
                .child(push.flex_1())
        })
        .child(
            div()
                .id("github-erase")
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .when(!can_erase, |d| d.opacity(0.45))
                .role(gpui::Role::Button)
                .aria_label(t("Remove the repo's copy"))
                .aria_disabled(!can_erase)
                .when(can_erase, |d| d.focusable().tab_stop(true).ring())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if can_erase {
                        this.confirm = Some(Confirm::GithubErase);
                        cx.notify();
                    }
                }))
                .child(theme::icon(Icon::Trash, 15.0, p.error))
                .child(ui::text(t("Remove the repo's copy"), 15.0, p.error)),
        )
        .into_any_element()
}
