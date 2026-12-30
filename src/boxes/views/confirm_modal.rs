use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::boxes::domain::Confirm;
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;

pub(crate) fn confirm_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    let pending = app.confirm.clone()?;
    let p = theme::palette();
    let (title, body, accept_label, danger, neutral): (String, String, String, bool, Option<bool>) = match &pending {
        Confirm::Entry(id) => {
            let name = app.boxes.session.as_ref().and_then(|s| s.vault.any(id)).map(|i| i.name().to_owned()).unwrap_or_else(|| "this".into());
            (t("Delete?").to_owned(), tf("“{name}” moves to the trash. Empty the trash to erase it for good.", &[("name", &name)]), t("Delete").to_owned(), true, None)
        }
        Confirm::Folder(id) => {
            let name = app.boxes.session.as_ref().and_then(|s| s.vault.folders.iter().find(|f| &f.id == id)).map(|f| f.name.clone()).unwrap_or_else(|| "This folder".into());
            (t("Delete folder?").to_owned(), tf("“{name}” will be deleted. Its contents move up one level.", &[("name", &name)]), t("Delete").to_owned(), true, None)
        }
        Confirm::Box => (t("Delete box file?").to_owned(), t("The box file is erased from disk for good, with everything in it. A copy on another device or in a repo is not touched.").to_owned(), t("Delete").to_owned(), true, None),
        Confirm::Reload => (t("Reload the box from disk?").to_owned(), t("Anything unsaved in this window is replaced by the file on disk.").to_owned(), t("Reload").to_owned(), false, None),
        Confirm::EmptyTrash => (t("Empty the trash?").to_owned(), t("Every record in the trash is erased for good, including document bytes. This cannot be undone.").to_owned(), t("Empty the trash").to_owned(), true, None),
        Confirm::RestoreVersion => (t("Restore the previous version?").to_owned(), t("The copy beside the box replaces this one, and what is on screen goes into that copy.").to_owned(), t("Restore").to_owned(), false, None),
        Confirm::ExportCsv { neutral } => (t("Export in plaintext?").to_owned(), t("Every password in the box is written to your Downloads folder, unencrypted. Delete it once you are done.").to_owned(), t("Export").to_owned(), false, Some(*neutral)),
        Confirm::GithubErase => (t("Remove the repo's copy?").to_owned(), t("The file is deleted from the GitHub repo. The box on this device stays where it is; the next send creates the repo file again.").to_owned(), t("Remove from repo").to_owned(), true, None),
        Confirm::RevokeAccess(id) => {
            let name = app
                .boxes
                .session
                .as_ref()
                .and_then(|s| s.vault.access_name(id))
                .unwrap_or("this password")
                .to_owned();
            (
                t("Remove this password?").to_owned(),
                tf(
                    "“{name}” stops opening this box. The box is re-encrypted under a new key; copies already made keep opening with the old password.",
                    &[("name", &name)],
                ),
                t("Remove").to_owned(),
                true,
                None,
            )
        }
        Confirm::ExportFile { id, neutral } => {
            let name = app.boxes.session.as_ref().and_then(|s| s.vault.any(id)).map(|i| i.name().to_owned()).unwrap_or_else(|| "This file".into());
            (t("Save it to disk?").to_owned(), tf("“{name}” leaves the box unencrypted in your Downloads folder.", &[("name", &name)]), t("Save to disk").to_owned(), false, Some(*neutral))
        }
    };
    let mut body_el = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(ui::dialog_header(
            title.clone(),
            cx.listener(|this, _, _, cx| {
                this.confirm = None;
                cx.notify();
            }),
        ))
        .when(neutral.is_some(), |d| {
            d.child(ui::checkbox(
                "confirm-neutral",
                neutral.unwrap_or(false),
                t("Use a neutral file name"),
                cx.listener(move |this, _, _, cx| {
                    this.confirm = match pending.clone() {
                        Confirm::ExportCsv { neutral } => {
                            Some(Confirm::ExportCsv { neutral: !neutral })
                        }
                        Confirm::ExportFile { id, neutral } => Some(Confirm::ExportFile {
                            id,
                            neutral: !neutral,
                        }),
                        other => Some(other),
                    };
                    cx.notify();
                }),
            ))
        })
        .child(ui::text(body, 15.0, p.muted))
        .child({
            let cancel = ui::button(
                "confirm-cancel",
                t("Cancel"),
                None,
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| {
                    this.confirm = None;
                    cx.notify();
                }),
            )
            .debug_selector(|| "confirm-cancel".to_owned());
            let accept = ui::button(
                "confirm-accept",
                accept_label,
                None,
                if danger {
                    ui::Kind::Danger
                } else {
                    ui::Kind::Primary
                },
                true,
                cx.listener(move |this, _, _, cx| {
                    let pending = this.confirm.clone();
                    if let Some(c) = pending {
                        this.apply_confirm(c, cx);
                    }
                }),
            )
            .debug_selector(|| "confirm-accept".to_owned());
            if ui::compact() {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .pt(px(6.0))
                    .w_full()
                    .child(accept.w_full())
                    .child(cancel.w_full())
            } else {
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(cancel)
                    .child(accept)
            }
        });
    let _ = &mut body_el;
    Some(ui::overlay(
        "confirm",
        title,
        window,
        cx.listener(|this, _, _, cx| {
            this.confirm = None;
            cx.notify();
        }),
        320.0,
        body_el.into_any_element(),
    ))
}
