use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::share;

use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

fn dismiss(app: &mut App) {
    app.reset_share();
}

pub(crate) fn share_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if !app.show_share {
        return None;
    }
    let p = theme::palette();
    let sending = app.share_target.is_some();
    let busy = app.share_busy;
    let close = cx.listener(|this, _, _, cx| {
        dismiss(this);
        cx.notify();
    });
    let heading = if sending {
        t("Share a record")
    } else {
        t("Open a share")
    };
    let body = if sending {
        let id = app.share_target.clone().unwrap_or_default();
        let name = app
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.vault.any(&id))
            .map(|it| it.name().to_owned())
            .unwrap_or_default();
        let passphrase = app.fields["share_passphrase"].clone();
        let to = app.fields["share_to"].clone();
        let action_id = id.clone();
        let action = if busy {
            ui::busy_primary("share-action", t("Sealing…"))
        } else {
            ui::button(
                "share-action",
                t("Seal it"),
                Some(Icon::Download),
                ui::Kind::Primary,
                true,
                cx.listener(move |this, _, _, cx| {
                    let pass = this.field_value("share_passphrase", cx);
                    let to = this.field_value("share_to", cx);
                    this.share_record(&action_id, &pass, &to, cx);
                }),
            )
            .w_full()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(ui::dialog_header(heading, close))
            .child(ui::text(
                tf("“{name}” leaves this box sealed", &[("name", &name)]),
                15.0,
                p.muted,
            ))
            .child(ui::hint(t(
                "a passphrase is the simpler way and the weaker one — the other party has to know it. A key is a line the two of you exchange once, and it never travels with the file",
            )))
            .child(ui::label(t("Passphrase")))
            .child(ui::field(&passphrase, busy))
            .child(ui::label(t("Their share key")))
            .child(ui::field(&to, busy))
            .child(ui::hint(t(
                "leave the passphrase empty to seal to the key; your own share key is at the bottom",
            )))
            .when_some(app.share_error.clone(), |d, error| {
                d.child(ui::text(error, 15.0, p.error))
            })
            .child(action)
            .child(
                ui::button(
                    "share-copy-key",
                    t("Copy my share key"),
                    Some(Icon::Key),
                    ui::Kind::Secondary,
                    !busy,
                    cx.listener(|this, _, _, cx| this.copy_share_key(cx)),
                )
                .w_full(),
            )
    } else {
        let file = app.share_file.clone();
        let label = file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let reading = file.is_some() && app.share_info.is_none();
        let info_error = match app.share_info.as_ref() {
            Some(Err(error)) => Some(error.clone()),
            Some(Ok(None)) if file.is_some() => {
                Some(t("That file is not a Pandora share").to_owned())
            }
            _ => None,
        };
        let info = app
            .share_info
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .and_then(|info| info.as_ref());
        let mode = info.map(|it| it.mode);
        let from = info.map(|it| it.from.clone()).unwrap_or_default();
        let identity = app
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.vault.share.as_ref())
            .is_some();
        let passphrase = app.fields["share_passphrase"].clone();
        let path = file.clone();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(ui::dialog_header(heading, close))
            .when(file.is_some(), |d| {
                d.child(ui::text(
                    if from.is_empty() {
                        tf("“{file}”", &[("file", &label)])
                    } else {
                        tf(
                            "“{file}”, sealed by {from}",
                            &[("file", &label), ("from", &from)],
                        )
                    },
                    15.0,
                    p.muted,
                ))
            })
            .when(file.is_none(), |d| {
                d.child(ui::hint(t(
                    "pick a .pandora-share file and enter its passphrase (or leave it empty when sealed to this box's key)",
                )))
            })
            .when(reading, |d| {
                d.child(ui::loading_row(t("Reading the share…")))
            })
            .when(mode == Some(share::Mode::Passphrase), |d| {
                d.child(ui::label(t("Passphrase")))
                    .child(ui::field(&passphrase, busy))
            })
            .when(
                mode == Some(share::Mode::Key) && !identity,
                |d| {
                    d.child(ui::hint(t(
                        "this share is sealed to a key, and this box has no key yet — the one it is for made it",
                    )))
                },
            )
            .when_some(info_error.or_else(|| app.share_error.clone()), |d, error| {
                d.child(ui::text(error, 15.0, p.error))
            });
        if path.is_some() {
            if busy {
                body = body.child(ui::busy_primary("share-action", t("Opening…")));
            } else if info.is_some() {
                body = body.child(
                    ui::button(
                        "share-action",
                        t("Open it"),
                        Some(Icon::Upload),
                        ui::Kind::Primary,
                        true,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(path) = path.clone() {
                                this.open_share_file(&path, cx);
                            }
                        }),
                    )
                    .w_full(),
                );
            }
        } else {
            body = body.child(
                ui::button(
                    "share-pick",
                    t("Pick a share file…"),
                    Some(Icon::Upload),
                    ui::Kind::Primary,
                    app.pick_rx.is_none(),
                    cx.listener(|this, _, _, cx| this.pick_share_file(cx)),
                )
                .w_full(),
            );
        }
        body
    };
    Some(ui::overlay(
        "share",
        heading,
        window,
        cx.listener(|this, _, _, cx| {
            dismiss(this);
            cx.notify();
        }),
        360.0,
        body.into_any_element(),
    ))
}
