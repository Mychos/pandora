use gpui::AnimationExt as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, Icon};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub fn context_menu(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    let menu = app.row_menu.clone()?;
    let id = menu.id;
    let point = menu.position;
    let p = theme::palette();
    let focus = app.focus.clone();
    let viewport = window.viewport_size();
    let compact = viewport.width.as_f32() < theme::BREAKPOINT;
    let top = if compact { theme::NAV } else { theme::CHROME };
    let width = 190.0;
    let height = 230.0;
    let x = point
        .x
        .as_f32()
        .min(viewport.width.as_f32() - width - 8.0)
        .max(8.0);
    let y = (point.y.as_f32() - top)
        .min(viewport.height.as_f32() - top - height - 8.0)
        .max(8.0);
    let mut panel = div()
        .id("row-menu")
        .debug_selector(|| "row-menu".to_owned())
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .flex()
        .flex_col()
        .py(px(6.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.hair)
        .bg(p.panel)
        .role(gpui::Role::Menu)
        .aria_label(t("Actions"))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation());
    match menu.kind {
        crate::shell::views::state::MenuKind::Login => {
            let open_id = id.clone();
            let type_id = id.clone();
            let share_id = id.clone();
            let delete_id = id.clone();
            panel = panel
                .child(menu_item(
                    focus.clone(),
                    "row-menu-open",
                    Icon::Key,
                    t("Open"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.select_login(&open_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-autotype",
                    Icon::Play,
                    t("Auto-type"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.select_login(&type_id, window, cx);
                        this.autotype_selected(cx);
                    }),
                ))
                .child(div().h(px(1.0)).my(px(5.0)).mx(px(10.0)).bg(p.hair))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-share",
                    Icon::Upload,
                    t("Share…"),
                    p.text,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        this.share_target = Some(share_id.clone());
                        this.share_error = None;
                        this.show_share = true;
                        cx.notify();
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-delete",
                    Icon::Trash,
                    t("Delete"),
                    p.error,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.selected = Some(delete_id.clone());
                        }
                        this.confirm =
                            Some(crate::boxes::domain::Confirm::Entry(delete_id.clone()));
                        cx.notify();
                    }),
                ));
        }
        crate::shell::views::state::MenuKind::Code => {
            let open_id = id.clone();
            let copy_id = id.clone();
            let delete_id = id.clone();
            panel = panel
                .child(menu_item(
                    focus.clone(),
                    "row-menu-open",
                    Icon::RefreshCw,
                    t("Open"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.select_otp(&open_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-copy-code",
                    Icon::Copy,
                    t("Copy code"),
                    p.text,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        this.copy_code(&copy_id, cx);
                    }),
                ))
                .child(div().h(px(1.0)).my(px(5.0)).mx(px(10.0)).bg(p.hair))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-delete",
                    Icon::Trash,
                    t("Delete"),
                    p.error,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.selected = None;
                        }
                        this.confirm =
                            Some(crate::boxes::domain::Confirm::Entry(delete_id.clone()));
                        cx.notify();
                    }),
                ));
        }
        crate::shell::views::state::MenuKind::DriveEntry => {
            let open_id = id.clone();
            let move_id = id.clone();
            let delete_id = id.clone();
            panel = panel
                .child(menu_item(
                    focus.clone(),
                    "row-menu-open",
                    Icon::Folder,
                    t("Open"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.open_entry(&open_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-move",
                    Icon::Folder,
                    t("Move to…"),
                    p.text,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.moving_entry = Some(move_id.clone());
                        }
                        cx.notify();
                    }),
                ))
                .child(div().h(px(1.0)).my(px(5.0)).mx(px(10.0)).bg(p.hair))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-delete",
                    Icon::Trash,
                    t("Delete"),
                    p.error,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        this.confirm =
                            Some(crate::boxes::domain::Confirm::Entry(delete_id.clone()));
                        cx.notify();
                    }),
                ));
        }
        crate::shell::views::state::MenuKind::Folder => {
            let open_id = id.clone();
            let rename_id = id.clone();
            let sub_id = id.clone();
            let note_id = id.clone();
            let delete_id = id.clone();
            panel = panel
                .child(menu_item(
                    focus.clone(),
                    "row-menu-open",
                    Icon::Folder,
                    t("Open"),
                    p.text,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.discard_drafts();
                            s.folder = Some(open_id.clone());
                            s.selected = None;
                            s.editing_entry = None;
                        }
                        cx.notify();
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-rename",
                    Icon::Pencil,
                    t("Rename…"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.edit_folder(&rename_id, window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-new-sub",
                    Icon::FolderPlus,
                    t("New subfolder"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.new_folder(Some(sub_id.clone()), window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-note-here",
                    Icon::Note,
                    t("New note here"),
                    p.text,
                    cx.listener(move |this, _, window, cx| {
                        this.row_menu = None;
                        this.add_note_in(Some(note_id.clone()), window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-file-here",
                    Icon::Paperclip,
                    t("New file here…"),
                    p.text,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        this.pick_files_in(Some(id.clone()), cx);
                    }),
                ))
                .child(div().h(px(1.0)).my(px(5.0)).mx(px(10.0)).bg(p.hair))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-delete",
                    Icon::Trash,
                    t("Delete"),
                    p.error,
                    cx.listener(move |this, _, _, cx| {
                        this.row_menu = None;
                        this.confirm =
                            Some(crate::boxes::domain::Confirm::Folder(delete_id.clone()));
                        cx.notify();
                    }),
                ));
        }
        crate::shell::views::state::MenuKind::DriveEmpty => {
            panel = panel
                .child(menu_item(
                    focus.clone(),
                    "row-menu-new-note",
                    Icon::Note,
                    t("New note"),
                    p.text,
                    cx.listener(|this, _, window, cx| {
                        this.row_menu = None;
                        this.add_note(window, cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-new-file",
                    Icon::Paperclip,
                    t("New file…"),
                    p.text,
                    cx.listener(|this, _, _, cx| {
                        this.row_menu = None;
                        this.pick_files(cx);
                    }),
                ))
                .child(menu_item(
                    focus.clone(),
                    "row-menu-new-folder",
                    Icon::FolderPlus,
                    t("New folder"),
                    p.text,
                    cx.listener(|this, _, window, cx| {
                        this.row_menu = None;
                        this.new_drive_folder(window, cx);
                    }),
                ));
        }
        crate::shell::views::state::MenuKind::PasswordEmpty => {
            panel = panel.child(menu_item(
                focus.clone(),
                "row-menu-new-password",
                Icon::Key,
                t("New password"),
                p.text,
                cx.listener(move |this, _, window, cx| {
                    this.row_menu = None;
                    this.add_login(window, cx);
                }),
            ));
        }
    }
    let menu = div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.row_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.row_menu = None;
                        cx.notify();
                    }),
                ),
        )
        .child(panel.with_animation(
            ElementId::Name("row-menu-appear".into()),
            crate::shared::ui::motion::enter(130),
            move |panel, delta| {
                panel
                    .top(px(y - 5.0 * (1.0 - delta)))
                    .opacity(0.55 + 0.45 * delta)
            },
        ))
        .into_any_element();
    Some(menu)
}
