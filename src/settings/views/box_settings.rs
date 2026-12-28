use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::model::Kind;

use super::*;
use crate::boxes::domain::Confirm;
use crate::settings::domain as prefs;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::{App, OpKind};
pub fn box_settings(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let scroll_handle = ui::scroll_handle("settings-scroll", window, cx);
    let p = theme::palette();
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let path = s.path.display().to_string();
    let meta = app.box_meta.as_ref().filter(|m| m.path == s.path);
    let size = meta.map_or(0, |m| m.size);
    let keyfile = s
        .creds
        .needs_keyfile()
        .map(|needed| if needed { t("required") } else { t("none") });
    let pw = s.vault.logins.len();
    let codes = s.vault.otps.len();
    let total = pw + s.vault.passkeys.len() + s.vault.drive.len() + codes;
    let (mut notes, mut files) = (0, 0);
    for entry in &s.vault.drive {
        match entry.kind() {
            Kind::Note => notes += 1,
            Kind::File => files += 1,
            _ => {}
        }
    }
    let dirs = s.vault.folders.len();
    let trashed = s.vault.trash.len();
    let remote = s.remote.clone().filter(|r| r.kind == prefs::FOLDER);
    let github_remote = s.remote.clone().filter(|r| r.kind == prefs::GITHUB);
    let backup = meta.is_some_and(|m| m.backup);
    let name_state = app.fields["settings_box_name"].clone();

    let entries = div()
        .w_full().flex().flex_col().gap(px(8.0))
        .child(ui::field_sized(&name_state, false, 35.0, 11.0, false))
        .child(kv("file", path, compact, window))
        .child(kv("size", ui::size_human(size as usize), compact, window))
        .child(kv("keyfile", keyfile.unwrap_or(t("none")).to_owned(), compact, window))
        .child(kv("entries", tf("{total}  ({pw} password · {notes} note · {files} file · {codes} code · {dirs} folder)",
            &[("total", &total), ("pw", &pw), ("notes", &notes), ("files", &files), ("codes", &codes), ("dirs", &dirs)]), compact, window))
        .child(ui::hint(t("move this one file anywhere to sync — GDrive, Dropbox, USB")))
        .child(
            if compact {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w_full()
                    .child(
                        ui::button(
                            "settings-export-csv",
                            t("Export CSV"),
                            Some(Icon::Download),
                            ui::Kind::Secondary,
                            true,
                            cx.listener(|this, _, _, cx| {
                                this.confirm = Some(Confirm::ExportCsv { neutral: false });
                                cx.notify();
                            }),
                        )
                        .w_full(),
                    )
                    .child(
                        ui::button(
                            "settings-import-csv",
                            t("Import CSV"),
                            Some(Icon::Upload),
                            ui::Kind::Secondary,
                            true,
                            cx.listener(|this, _, _, cx| this.pick_import(cx)),
                        )
                        .w_full(),
                    )
            } else {
                div()
                    .flex()
                    .gap(px(12.0))
                    .w_full()
                    .child(
                        ui::button(
                            "settings-export-csv",
                            t("Export CSV"),
                            Some(Icon::Download),
                            ui::Kind::Secondary,
                            true,
                            cx.listener(|this, _, _, cx| {
                                this.confirm = Some(Confirm::ExportCsv { neutral: false });
                                cx.notify();
                            }),
                        )
                        .flex_1(),
                    )
                    .child(
                        ui::button(
                            "settings-import-csv",
                            t("Import CSV"),
                            Some(Icon::Upload),
                            ui::Kind::Secondary,
                            true,
                            cx.listener(|this, _, _, cx| this.pick_import(cx)),
                        )
                        .flex_1(),
                    )
            },
        )
        .child(ui::button(
            "settings-open-share",
            t("Open a share…"),
            Some(Icon::Upload),
            ui::Kind::Secondary,
            true,
            cx.listener(|this, _, _, cx| {
                this.share_target = None;
                this.share_error = None;
                this.pick_share_file(cx);
            }),
        )
        .w_full())
        .child(
            div()
                .py(px(8.0))
                .max_w(px(330.0))
                .child(
                    ui::hint(t("unencrypted CSV, no attachments — delete the export when you are done. Import reads a CSV, a Bitwarden .json, a 1Password .1pux or a KeePass .xml; it never overwrites entries already in the box, and the file stays where it is"))
                        .line_height(px(14.0)),
                ),
        )
        .child(div().h(px(6.0)))
        .child(ui::button("settings-restore", t("Restore previous version"), Some(Icon::RefreshCw), ui::Kind::Secondary, backup, cx.listener(|this, _, _, cx| {
            this.confirm = Some(Confirm::RestoreVersion);
            cx.notify();
        })).w_full())
        .child(div().h(px(4.0)))
        .child(
            div().id("settings-delete-box").flex().items_center().gap(px(8.0)).cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(t("Delete box file"))
                .focusable().tab_stop(true).ring().on_click(cx.listener(|this, _, _, cx| {
                    this.confirm = Some(Confirm::Box);
                    cx.notify();
                }))
                .child(theme::icon(Icon::Trash, 15.0, p.error))
                .child(ui::text(t("Delete box file"), 15.0, p.error)),
        );
    let box_card = card("", entries.into_any_element());

    let mirror_card = card(
        t("Folder mirror"),
        mirror_card_body(app, remote, window, cx),
    );
    let github_card = github_remote
        .map(|remote| card(t("GitHub repo"), github_card_body(app, remote, window, cx)));

    let busy_change = matches!(&app.op_kind, Some(OpKind::ChangePassword));
    let cur_state = app.fields["change_current"].clone();
    let new_state = app.fields["change_new"].clone();
    let conf_state = app.fields["change_confirm"].clone();
    let key_state = app.fields["change_keyfile"].clone();
    let new_len = new_state.read(cx).value().len();
    let needs_keyfile = app
        .boxes
        .session
        .as_ref()
        .and_then(|s| s.creds.needs_keyfile());
    let strength = ((new_len as f32) / 24.0).clamp(0.0, 1.0);
    let master_body = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(7.2))
        .when(busy_change, |d| d.opacity(0.6))
        .child(secret_row(
            &cur_state,
            "change_current",
            t("current password"),
            cx,
        ))
        .child(secret_row(
            &new_state,
            "change_new",
            t("new password (min 12)"),
            cx,
        ))
        .child(secret_row(
            &conf_state,
            "change_confirm",
            t("confirm new"),
            cx,
        ))
        .child(
            div().w_full().h(px(4.0)).rounded(px(2.0)).bg(p.hair).child(
                div()
                    .h_full()
                    .w(gpui::relative(strength))
                    .rounded(px(2.0))
                    .bg(if strength > 0.5 { ACCENT } else { p.error }),
            ),
        )
        .when(needs_keyfile != Some(false), |d| {
            d.child(ui::credential_field(&key_state, busy_change))
        })
        .child(
            ui::button(
                "settings-change-password",
                if busy_change {
                    t("Updating…")
                } else {
                    t("Update password")
                },
                None,
                ui::Kind::Primary,
                !busy_change,
                cx.listener(|this, _, _, cx| this.change_password(cx)),
            )
            .w_full(),
        );
    let master_card = card(t("Master password"), master_body.into_any_element());

    let recovery_body = recovery_card(app, cx);
    let recovery_card = card(t("Recovery code"), recovery_body);

    let lock_card = card(t("Lock on inactivity"), lock_card_body(app, cx));
    let clip_card = card(t("Clipboard"), clipboard_card_body(app, cx));
    let attempts_card = card(t("Unlock attempts"), attempts_card_body(app, cx));
    let trash_card = card(t("Trash"), trash_card_body(app, trashed, window, cx));
    let browsers_card = card(t("Browsers"), browsers_card_body(app, cx));
    let agent_card = card(t("SSH agent"), agent_card_body(app, cx));
    let key_card = card(t("YubiKey"), key_card_body(app, cx));
    let footer = footer(app, cx);

    let content = div()
        .w_full()
        .max_w(px(theme::COLUMN))
        .flex()
        .flex_col()
        .gap(px(if compact { 20.0 } else { 24.0 }))
        .child(box_card)
        .child(mirror_card)
        .when_some(github_card, |d, github_card| d.child(github_card))
        .child(master_card)
        .child(recovery_card)
        .child(key_card)
        .child(lock_card)
        .child(clip_card)
        .child(attempts_card)
        .child(trash_card)
        .child(browsers_card)
        .child(agent_card)
        .child(footer);

    div()
        .size_full()
        .bg(p.paper)
        .flex()
        .flex_col()
        .pt(px(if compact { 14.0 } else { 20.0 }))
        .pb(px(if compact { 14.0 } else { 20.0 }))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    div()
                        .id("settings-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll_handle)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .justify_center()
                                .pl(px(if compact { 14.0 } else { 20.0 }))
                                .pr(px(if compact { 14.0 } else { 20.0 }))
                                .child(content),
                        ),
                )
                .child(
                    ui::scroll_fade(&scroll_handle, p.paper)
                        .left(px(if compact { 14.0 } else { 20.0 }))
                        .right(px(if compact { 14.0 } else { 20.0 })),
                )
                .child(ui::scrollbar(
                    "settings",
                    &scroll_handle,
                    ui::page_rail(if compact { 14.0 } else { 20.0 }),
                    compact,
                    window,
                    cx,
                )),
        )
        .into_any_element()
}
