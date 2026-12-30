use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn agent_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let socket_field = app.fields["ssh_socket"].clone();
    let on = app.prefs.ssh_agent;
    let socket = pandora_core::shared::socket::display(&pandora_core::agent_core::socket_path(
        &app.prefs.ssh_socket,
    ));
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .child(ui::checkbox(
            "ssh-agent-toggle",
            on,
            t("Serve the box's SSH keys on a socket"),
            cx.listener(|this, _, _, cx| this.toggle_ssh_agent(cx)),
        ))
        .child(ui::credential_field(&socket_field, false))
        .child(ui::hint(tf(
            "point SSH_AUTH_SOCK at {path}",
            &[("path", &socket.display().to_string())],
        )))
        .child(ui::hint(t(
            "only the keys you allow are listed and sign; the channel is private and answers only while a box is unlocked",
        )));
    let keys: Vec<(String, String, bool)> = app
        .boxes
        .session
        .as_ref()
        .map(|s| {
            s.vault
                .ssh_keys
                .iter()
                .map(|k| (k.id.clone(), k.name.clone(), k.allowed))
                .collect()
        })
        .unwrap_or_default();
    if app.boxes.session.is_none() {
        body = body.child(ui::hint(t("open a box to manage its keys")));
    }
    for (index, (id, name, allowed)) in keys.into_iter().enumerate() {
        let toggle_id = id.clone();
        let copy_id = id.clone();
        let delete_id = id.clone();
        let edit_id = id.clone();
        let editing = app.ssh_editing.as_deref() == Some(id.as_str());
        let aria_name = name.clone();
        let copy_label = format!("Copy public key {aria_name}");
        let delete_label = format!("Delete {aria_name}");
        let edit_label = format!("Rename {aria_name}");
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .child(ui::checkbox_named(
                    gpui::ElementId::Name(format!("ssh-key-{index}").into()),
                    allowed,
                    "",
                    aria_name.clone(),
                    cx.listener(move |this, _, _, cx| this.toggle_ssh_allowed(&toggle_id, cx)),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::text(name, 15.0, p.text)),
                )
                .child(ui::icon_button(
                    gpui::ElementId::Name(format!("ssh-edit-{index}").into()),
                    Icon::Pencil,
                    p.muted,
                    13.0,
                    24.0,
                    true,
                    edit_label,
                    cx.listener(move |this, _, window, cx| this.edit_ssh_key(&edit_id, window, cx)),
                ))
                .child(ui::icon_button(
                    gpui::ElementId::Name(format!("ssh-copy-{index}").into()),
                    Icon::Copy,
                    p.muted,
                    13.0,
                    24.0,
                    true,
                    copy_label,
                    cx.listener(move |this, _, _, cx| this.copy_ssh_key(&copy_id, cx)),
                ))
                .child(ui::icon_button(
                    gpui::ElementId::Name(format!("ssh-del-{index}").into()),
                    Icon::Trash,
                    p.error,
                    13.0,
                    24.0,
                    true,
                    delete_label,
                    cx.listener(move |this, _, _, cx| this.delete_ssh_key(&delete_id, cx)),
                )),
        );
        if editing {
            let name_field = app.fields["ssh_key_name"].clone();
            let comment_field = app.fields["ssh_key_comment"].clone();
            let save_id = id.clone();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .w_full()
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.hair)
                    .bg(p.panel)
                    .child(ui::label(t("Key name")))
                    .child(ui::record_field(&name_field, false))
                    .child(ui::label(t("Comment")))
                    .child(ui::record_field(&comment_field, false))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .w_full()
                            .child(
                                ui::button(
                                    "ssh-key-save",
                                    t("Save"),
                                    None,
                                    ui::Kind::Primary,
                                    true,
                                    cx.listener(move |this, _, _, cx| {
                                        this.save_ssh_key(&save_id, cx)
                                    }),
                                )
                                .flex_1(),
                            )
                            .child(
                                ui::button(
                                    "ssh-key-cancel",
                                    t("Cancel"),
                                    None,
                                    ui::Kind::Secondary,
                                    true,
                                    cx.listener(move |this, _, _, cx| this.cancel_ssh_key(cx)),
                                )
                                .flex_1(),
                            ),
                    ),
            );
        }
    }
    if app.boxes.session.is_some() {
        let compact = crate::shared::ui::compact();
        let add = ui::button(
            "ssh-add",
            t("Add a key"),
            Some(Icon::Plus),
            ui::Kind::Secondary,
            true,
            cx.listener(|this, _, _, cx| this.add_ssh_key(cx)),
        );
        let import = ui::button(
            "ssh-import",
            t("Import a key"),
            Some(Icon::Plus),
            ui::Kind::Secondary,
            true,
            cx.listener(|this, _, _, cx| this.pick_ssh_key(cx)),
        );
        body = body.child(div().h(px(2.0))).child(if compact {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w_full()
                .child(add.w_full())
                .child(import.w_full())
        } else {
            div()
                .flex()
                .gap(px(8.0))
                .w_full()
                .child(add.flex_1())
                .child(import.flex_1())
        });
    }
    body.into_any_element()
}
