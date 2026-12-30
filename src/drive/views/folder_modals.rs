use gpui::InteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Confirm;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

pub fn folder_modals(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Vec<AnyElement> {
    let p = theme::palette();
    let state = app.fields["folder_name"].clone();
    let mut out = Vec::new();
    let creating = app
        .boxes
        .session
        .as_ref()
        .is_some_and(|s| s.new_folder.is_some());
    let editing = app
        .boxes
        .session
        .as_ref()
        .and_then(|s| s.editing_folder.clone());
    if creating {
        let body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(ui::dialog_header(
                t("New folder"),
                cx.listener(|this, _, _, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.new_folder = None;
                    }
                    cx.notify();
                }),
            ))
            .child(ui::field(&state, false))
            .child({
                let cancel = ui::button(
                    "folder-cancel",
                    t("Cancel"),
                    None,
                    ui::Kind::Secondary,
                    true,
                    cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.new_folder = None;
                        }
                        cx.notify();
                    }),
                );
                let create = ui::button(
                    "folder-create",
                    t("Create"),
                    Some(Icon::FolderPlus),
                    ui::Kind::Primary,
                    true,
                    cx.listener(|this, _, window, cx| this.confirm_new_folder(window, cx)),
                );
                if ui::compact() {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .w_full()
                        .child(create.w_full())
                        .child(cancel.w_full())
                } else {
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(cancel)
                        .child(create)
                }
            });
        out.push(ui::overlay(
            "new-folder",
            t("New folder"),
            window,
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.new_folder = None;
                }
                cx.notify();
            }),
            340.0,
            body.into_any_element(),
        ));
    }
    if let Some(id) = editing {
        let id_del = id.clone();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(ui::dialog_header(
                t("Folder"),
                cx.listener(|this, _, _, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.editing_folder = None;
                    }
                    cx.notify();
                }),
            ))
            .child(ui::field(&state, false))
            .child({
                let shift = if ui::compact() { 0.0 } else { 7.0 };
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .w_full()
                    .child(ui::button(
                        "folder-edit-cancel",
                        t("Cancel"),
                        None,
                        ui::Kind::Secondary,
                        true,
                        cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.boxes.session.as_mut() {
                                s.editing_folder = None;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(ui::button(
                        "folder-edit-save",
                        t("Save"),
                        None,
                        ui::Kind::Primary,
                        true,
                        cx.listener(|this, _, window, cx| this.confirm_edit_folder(window, cx)),
                    ))
                    .child(
                        ui::icon_button(
                            "folder-delete",
                            Icon::Trash,
                            p.error,
                            16.0,
                            28.0,
                            true,
                            "Delete",
                            cx.listener(move |this, _, _, cx| {
                                this.confirm = Some(Confirm::Folder(id_del.clone()));
                                if let Some(s) = this.boxes.session.as_mut() {
                                    s.editing_folder = None;
                                }
                                cx.notify();
                            }),
                        )
                        .debug_selector(|| "folder-delete".to_owned())
                        .mr(px(-shift)),
                    )
            });
        out.push(ui::overlay(
            "edit-folder",
            t("Folder"),
            window,
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.editing_folder = None;
                }
                cx.notify();
            }),
            340.0,
            body.into_any_element(),
        ));
    }
    out
}
