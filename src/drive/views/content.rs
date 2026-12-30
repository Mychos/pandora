use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};

use super::*;
use crate::drive::domain::{self, DriveKind};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::Kind;

pub(super) fn file_icon(s: &crate::shell::domain::Session, id: &str) -> Icon {
    use domain::FileKind;
    let Some(cache) = &s.drive_cache else {
        return Icon::File;
    };
    match cache.file_kind(&s.vault, id) {
        FileKind::Audio => Icon::FileAudio,
        FileKind::Video => Icon::FileVideo,
        FileKind::Archive => Icon::FileArchive,
        FileKind::Code => Icon::FileCode,
        FileKind::Image => Icon::FileImage,
        FileKind::Text => Icon::FileText,
        FileKind::Other => Icon::File,
    }
}

fn card(
    session: &crate::shell::domain::Session,
    cx: &mut Context<App>,
    row: &crate::drive::domain::DriveRow,
    drop_over: bool,
    allow_drag: bool,
) -> AnyElement {
    let p = theme::palette();
    let id = &row.id;
    let name = &row.name;
    let open_id = id.clone();
    let debug_id = row.element_id.clone();
    let menu_id = id.clone();
    let drag_id = id.clone();
    let drag_name = name.clone();
    let move_id = id.clone();
    let drop_anchor = id.clone();
    let folder = matches!(row.kind, DriveKind::Folder);
    let (icon, tint) = match row.kind {
        DriveKind::Folder => (Icon::Folder, ACCENT),
        DriveKind::Note => (Icon::Note, theme::tag_color(Kind::Note)),
        DriveKind::File(_) => (file_icon(session, id), theme::tag_color(Kind::File)),
    };
    let edit_id = id.clone();
    let folder_target = id.clone();
    let folder_move = id.clone();
    div()
        .id(ElementId::Name(row.element_id.clone()))
        .debug_selector(move || debug_id.to_string())
        .relative()
        .group("drive-card")
        .flex_none()
        .w(px(CARD_W))
        .h(px(CARD_H))
        .pt(px(9.0))
        .pb(px(9.0))
        .pl(px(11.0))
        .pr(px(11.0))
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .border_1()
        .border_color(p.hair)
        .bg(p.panel)
        .hover(|s| s.bg(p.elev))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label(name.clone())
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                this.row_menu = Some(crate::shell::views::state::RowMenu {
                    kind: if folder {
                        crate::shell::views::state::MenuKind::Folder
                    } else {
                        crate::shell::views::state::MenuKind::DriveEntry
                    },
                    id: menu_id.to_string(),
                    position: event.position,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .when(allow_drag, {
            let cx_drag = &mut *cx;
            move |d| {
                let d = if folder {
                    d.on_drag(
                        FolderDrag {
                            id: drag_id,
                            name: drag_name,
                        },
                        |drag, _, _, cx| {
                            cx.new(|_| FolderDragPreview {
                                name: drag.name.clone(),
                            })
                        },
                    )
                } else {
                    d.on_drag(
                        DriveDrag {
                            id: drag_id,
                            name: drag_name,
                        },
                        |drag, _, _, cx| {
                            cx.new(|_| DriveDragPreview {
                                name: drag.name.clone(),
                            })
                        },
                    )
                };
                d.on_drag_move(cx_drag.listener(
                    move |this, event: &gpui::DragMoveEvent<DriveDrag>, _, cx| {
                        let after = event.event.position.x > event.bounds.center().x;
                        let hit = event.bounds.contains(&event.event.position);
                        if hit {
                            this.drop_into = folder;
                            if this.drop_over.as_deref() != Some(move_id.as_str())
                                || this.drop_after != after
                            {
                                this.drop_over = Some(move_id.to_string());
                                this.drop_after = after;
                                cx.notify();
                            }
                        } else if this.drop_over.as_deref() == Some(move_id.as_str()) {
                            this.drop_over = None;
                            cx.notify();
                        }
                    },
                ))
                .when(folder, |d| {
                    d.on_drag_move(cx_drag.listener(
                        move |this, event: &gpui::DragMoveEvent<FolderDrag>, _, cx| {
                            if event.bounds.contains(&event.event.position) {
                                let fraction = (event.event.position.x - event.bounds.left())
                                    .as_f32()
                                    / CARD_W;
                                this.drop_into = (0.3..=0.7).contains(&fraction);
                                this.drop_after = fraction > 0.5;
                                this.drop_over = Some(folder_move.to_string());
                                cx.notify();
                            } else if this.drop_over.as_deref() == Some(folder_move.as_str()) {
                                this.drop_over = None;
                                cx.notify();
                            }
                        },
                    ))
                    .on_drop(cx_drag.listener(
                        move |this, drag: &FolderDrag, _, cx| {
                            let into = std::mem::take(&mut this.drop_into);
                            let after = std::mem::take(&mut this.drop_after);
                            this.drop_over = None;
                            if into {
                                this.move_record_to(&drag.id, Some(folder_target.to_string()), cx);
                            } else {
                                this.reorder_record(&drag.id, &folder_target, after, cx);
                            }
                        },
                    ))
                })
                .can_drop(move |value, _, _| {
                    value.is::<DriveDrag>() || (folder && value.is::<FolderDrag>())
                })
                .on_drop(cx_drag.listener(
                    move |this, drag: &DriveDrag, _, cx| {
                        let after = this.drop_after;
                        this.drop_over = None;
                        this.drop_after = false;
                        this.drop_into = false;
                        if folder {
                            this.move_record_to(&drag.id, Some(drop_anchor.to_string()), cx);
                        } else {
                            this.reorder_record(drag.id.as_str(), drop_anchor.as_str(), after, cx);
                        }
                    },
                ))
            }
        })
        .when(drop_over, |d| d.bg(p.accent_dim).border_color(ACCENT))
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(
            cx.listener(move |this, _, window, cx| this.open_entry(open_id.as_str(), window, cx)),
        )
        .child(theme::icon(icon, 20.0, tint))
        .child(div().mt(px(16.0)).min_w(px(0.0)).child(ui::truncated(
            name.clone(),
            15.0,
            p.text,
            false,
        )))
        .when(folder, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(2.))
                    .right(px(2.))
                    .when(session.selected.as_deref() != Some(id.as_str()), |d| {
                        d.invisible()
                    })
                    .group_hover("drive-card", |s| s.visible())
                    .child(ui::icon_button(
                        format!("card-edit-{edit_id}"),
                        Icon::Pencil,
                        p.muted,
                        13.,
                        22.,
                        true,
                        "Edit this folder",
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.edit_folder(&edit_id, window, cx)
                        }),
                    )),
            )
        })
        .when_some(
            match row.kind {
                DriveKind::File(bytes) => Some(bytes),
                _ => None,
            },
            |d, bytes| {
                d.child(div().mt(px(8.)).child(ui::truncated(
                    ui::size_human(bytes),
                    theme::SMALL,
                    p.faint,
                    false,
                )))
            },
        )
        .into_any_element()
}

pub(super) fn content(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
    compact: bool,
) -> AnyElement {
    let p = theme::palette();
    let grid_handle = ui::scroll_handle("drive-grid-scroll", window, cx);
    let gutter = ui::gutter(&grid_handle, cx);
    let allow_drag = !window.last_input_was_touch();
    let search = app.fields["drive_search"].clone();
    let needs_notes = app
        .boxes
        .session
        .as_mut()
        .is_some_and(crate::drive::app::ensure_drive);
    if needs_notes {
        app.request_drive_notes(cx);
    }
    app.request_file_kinds();
    let searching_notes = app.drive_search_rx.is_some();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(cache) = s.drive_cache.as_ref() else {
        return div().into_any_element();
    };
    let folder = s.folder.as_deref();
    let vault_name = cache.vault_name.clone();

    let side = if compact { 44.0 } else { 28.0 };
    let glyph = if compact { 18.0 } else { 15.0 };
    let actions = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(ui::icon_button(
            "drive-new-folder",
            Icon::FolderPlus,
            ACCENT,
            glyph,
            side,
            true,
            "New folder",
            cx.listener(|this, _, window, cx| this.new_drive_folder(window, cx)),
        ))
        .child(ui::icon_button(
            "drive-new",
            Icon::Plus,
            ACCENT,
            glyph,
            side,
            true,
            "New note or file",
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.show_new = true;
                }
                cx.notify();
            }),
        ));
    let header = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(ui::search_box("drive-search", &search, 32.0)),
        )
        .child(actions);

    let mut crumbs = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_wrap()
        .pt(px(2.0));
    let root_id: Option<String> = None;
    crumbs = crumbs.child(
        div()
            .id("crumb-root")
            .debug_selector(|| "crumb-root".to_owned())
            .cursor_pointer()
            .on_drag_move(
                cx.listener(|this, event: &gpui::DragMoveEvent<DriveDrag>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let key = "tree:root".to_owned();
                        if this.drop_over.as_deref() != Some(key.as_str()) {
                            this.drop_over = Some(key);
                            this.drop_into = true;
                            this.drop_after = false;
                            cx.notify();
                        }
                    }
                }),
            )
            .on_drag_move(
                cx.listener(|this, event: &gpui::DragMoveEvent<FolderDrag>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let key = "tree:root".to_owned();
                        if this.drop_over.as_deref() != Some(key.as_str()) {
                            this.drop_over = Some(key);
                            this.drop_into = true;
                            this.drop_after = false;
                            cx.notify();
                        }
                    }
                }),
            )
            .when(app.drop_over.as_deref() == Some("tree:root"), |d| {
                d.rounded(px(8.0))
                    .border_1()
                    .border_color(ACCENT)
                    .px(px(4.0))
            })
            .can_drop(|value, _, _| value.is::<DriveDrag>() || value.is::<FolderDrag>())
            .on_drop(cx.listener(move |this, drag: &DriveDrag, _, cx| {
                this.drop_over = None;
                this.drop_into = false;
                this.move_record_to(&drag.id, None, cx);
            }))
            .on_drop(cx.listener(move |this, drag: &FolderDrag, _, cx| {
                this.drop_over = None;
                this.drop_into = false;
                this.move_record_to(&drag.id, None, cx);
            }))
            .role(gpui::Role::Button)
            .aria_label(vault_name.clone())
            .aria_selected(folder.is_none())
            .focusable()
            .tab_stop(true)
            .ring()
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.folder = root_id.clone();
                    s.selected = None;
                }
                ui::restore_later(window, cx);
                cx.notify();
            }))
            .child(ui::text(
                vault_name.clone(),
                15.0,
                if folder.is_none() { p.text } else { p.muted },
            )),
    );
    for (id, name) in &cache.trail {
        let here = folder == Some(id.as_str());
        let go = id.clone();
        crumbs = crumbs
            .child(theme::icon(Icon::ChevronRight, 12.0, p.faint))
            .child(
                div()
                    .id(ElementId::Name(format!("crumb-{id}").into()))
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(name.clone())
                    .aria_selected(here)
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.folder = Some(go.to_string());
                            s.selected = None;
                        }
                        ui::restore_later(window, cx);
                        cx.notify();
                    }))
                    .child(ui::text(
                        name.clone(),
                        15.0,
                        if here { p.text } else { p.muted },
                    )),
            );
    }
    if let Some(edit_id) = folder.map(str::to_owned) {
        crumbs = crumbs.child(div().flex_1()).child(
            div()
                .flex_none()
                .h(px(20.0))
                .flex()
                .items_center()
                .child(ui::icon_button(
                    "drive-edit-folder",
                    Icon::Pencil,
                    p.muted,
                    14.0,
                    28.0,
                    true,
                    "Edit this folder",
                    cx.listener(move |this, _, window, cx| this.edit_folder(&edit_id, window, cx)),
                )),
        );
    }

    let rows = &cache.rows;
    // Use the laid-out grid width so the tree divider and frame
    // affect wrapping and virtualization in exactly the same way.
    let column_count =
        move |width: f32| (((width - gutter + 12.0) / (CARD_W + 12.0)).floor() as usize).max(1);
    let columns = column_count(grid_handle.bounds().size.width.as_f32());
    if rows.len() > 8 {
        let handle = grid_handle.clone();
        let view = cx.entity_id();
        cx.defer(move |cx| {
            if column_count(handle.bounds().size.width.as_f32()) != columns {
                cx.notify(view);
            }
        });
    }
    let total_rows = rows.len().div_ceil(columns);
    let scrolled = (-grid_handle.offset().y.as_f32()).max(0.0);
    let viewport = window.viewport_size().height.as_f32();
    let row_window =
        crate::shared::ui::visible_window(total_rows, scrolled, viewport, CARD_H + 12.0, 1, 8);
    let grid: AnyElement = if let Some((start_row, end_row)) = row_window {
        let mut column = div().flex().flex_col().gap(px(12.0)).w_full();
        if start_row > 0 {
            column = column.child(
                div()
                    .w_full()
                    .h(px(start_row as f32 * (CARD_H + 12.0) - 12.0)),
            );
        }
        for chunk in rows
            .chunks(columns)
            .skip(start_row)
            .take(end_row.saturating_sub(start_row))
        {
            let mut line = div().flex().gap(px(12.0)).w_full();
            for row in chunk {
                let drop_over = s.selected.as_deref() == Some(row.id.as_str())
                    || app.drop_over.as_deref() == Some(row.id.as_str());
                line = line.child(card(s, cx, row, drop_over, allow_drag));
            }
            column = column.child(line);
        }
        let after = total_rows.saturating_sub(end_row);
        if after > 0 {
            column = column.child(div().w_full().h(px(after as f32 * (CARD_H + 12.0) - 12.0)));
        }
        column.into_any_element()
    } else {
        let mut wrap = div().flex().flex_wrap().gap(px(12.0)).w_full();
        for row in rows {
            let drop_over = s.selected.as_deref() == Some(row.id.as_str())
                || app.drop_over.as_deref() == Some(row.id.as_str());
            wrap = wrap.child(card(s, cx, row, drop_over, allow_drag));
        }
        wrap.into_any_element()
    };
    let area = div()
        .id("drive-area")
        .debug_selector(|| "drive-area".to_owned())
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut()
                    && s.selected.take().is_some()
                {
                    cx.notify();
                }
            }),
        )
        .relative()
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.row_menu = Some(crate::shell::views::state::RowMenu {
                    kind: crate::shell::views::state::MenuKind::DriveEmpty,
                    id: String::new(),
                    position: event.position,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        );
    let area = if rows.is_empty() {
        let empty = if searching_notes {
            ui::loading_row(t("Searching notes…")).into_any_element()
        } else if s.search.trim().is_empty() {
            ui::empty(
                t("this folder is empty"),
                t("drop files here, or press + to add a note or file"),
            )
            .into_any_element()
        } else {
            ui::empty(t("nothing matches your search"), "").into_any_element()
        };
        area.child(empty)
    } else {
        area.child(
            div()
                .id("drive-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&grid_handle)
                .pr(px(gutter))
                .child(div().w_full().child(grid)),
        )
        .child(ui::scroll_fade(&grid_handle, p.paper))
        .child(ui::scrollbar(
            "drive-grid",
            &grid_handle,
            0.0,
            compact,
            window,
            cx,
        ))
    };
    let body = div()
        .size_full()
        .p(px(theme::page(compact)))
        .flex()
        .flex_col()
        .gap(px(if compact { 16.0 } else { 26.0 }))
        .child(header)
        .child(crumbs)
        .when(searching_notes && !rows.is_empty(), |d| {
            d.child(ui::loading_row(t("Searching notes…")))
        })
        .child(area);
    body.into_any_element()
}
