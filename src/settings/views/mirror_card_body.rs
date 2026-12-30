use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use super::*;
use crate::settings::domain as prefs;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn mirror_card_body(
    app: &mut App,
    remote: Option<prefs::Remote>,
    window: &Window,
    cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let on = remote.is_some();
    let syncing = app.github_busy;
    let picking = app.pick_rx.is_some();
    let mut body = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(ui::checkbox(
            "mirror-toggle",
            on,
            t("Mirror this box to a folder"),
            cx.listener(move |this, _, _, cx| {
                if on {
                    this.forget_mirror(cx);
                } else {
                    this.pick_folder_mirror(cx);
                }
            }),
        ));
    if let Some(r) = remote {
        let status = if r.read_only {
            t("the folder is read-only — the mirror is paused").to_owned()
        } else if r.blocked {
            t("the folder holds another box — choose another folder").to_owned()
        } else if r.stamp == 0 && r.digest.is_empty() {
            t("not synced to the folder yet").to_owned()
        } else {
            t("synced to the folder").to_owned()
        };
        body = body
            .child(ui::truncated(r.folder.clone(), 12.5, p.muted, false))
            .child(kv("file", r.file.clone(), false, window))
            .child(ui::hint(status))
            .child(
                ui::button(
                    "mirror-sync",
                    t("Sync now"),
                    Some(Icon::RefreshCw),
                    ui::Kind::Secondary,
                    !syncing && !picking,
                    cx.listener(|this, _, _, cx| this.sync_folder(cx)),
                )
                .w_full(),
            );
    } else {
        body = body.child(ui::hint(t(
            "no folder is mirrored — choose one to keep this box's file there",
        )));
    }
    body.child(
        ui::button(
            "mirror-choose",
            t("Choose a folder…"),
            Some(Icon::Folder),
            ui::Kind::Secondary,
            !syncing && !picking,
            cx.listener(|this, _, _, cx| this.pick_folder_mirror(cx)),
        )
        .w_full(),
    )
    .into_any_element()
}
