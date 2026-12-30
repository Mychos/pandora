use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

use super::*;
pub(super) fn tree_view(
    app: &mut App,
    window: &Window,
    cx: &mut Context<App>,
    viewport: Option<(&gpui::ScrollHandle, f32)>,
) -> AnyElement {
    if let Some(s) = app.boxes.session.as_mut() {
        if !s.collapsed.is_empty() && s.folder.is_some() {
            for parent in pandora_core::vault::tree::path(&s.vault, s.folder.as_deref()) {
                s.collapsed.remove(&parent.id);
            }
        }
        crate::drive::app::ensure_tree(s);
    }
    let p = theme::palette();
    let allow_drag = !window.last_input_was_touch();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(cache) = s.drive_tree.as_ref() else {
        return div().into_any_element();
    };
    let current = s.folder.as_deref();
    let drop_over = app.drop_over.as_deref();
    let pitch = 34.0 + 6.0;
    let window_range = viewport.and_then(|(handle, height)| {
        let scrolled = (-handle.offset().y.as_f32()).max(0.0);
        crate::shared::ui::visible_window(cache.rows.len(), scrolled, height, pitch, 2, 40)
    });
    let (start, end) = window_range.unwrap_or((0, cache.rows.len()));
    let mut out = div().flex().flex_col().gap(px(6.0)).w_full();
    if cache.rows.is_empty() {
        out = out.child(ui::hint(t("no folders yet")));
    }
    if start > 0 {
        out = out.child(div().w_full().h(px(start as f32 * pitch - 6.0)));
    }
    for row in cache
        .rows
        .iter()
        .skip(start)
        .take(end.saturating_sub(start))
    {
        let id = &row.id;
        let name = &row.name;
        let here = current == Some(id.as_str());
        let open_id = id.clone();
        let edit_id = id.clone();
        let toggle_id = id.clone();
        let selected = s.selected.as_deref() == Some(id.as_str());
        let folded = s.collapsed.contains(id.as_str());
        let menu_id = id.clone();
        let drag_folder_id = id.clone();
        let drag_folder_name = name.clone();
        let drop_folder_target = id.clone();
        let drop_folder_target2 = id.clone();
        let move_hot_drive = id.clone();
        let move_hot_folder = id.clone();
        let dropped_here = drop_over.is_some_and(|key| {
            key.strip_prefix("tree:")
                .is_some_and(|target| target == id.as_str())
        });
        out = out.child(
            div()
                .id(ElementId::Name(row.element_id.clone()))
                .w_full()
                .h(px(34.0))
                .pl(px(row.depth as f32 * 20.0))
                .flex()
                .items_center()
                .group("drive-tree-row")
                .pr(px(14.0))
                .rounded(px(8.0))
                .when(here || selected, |d| {
                    d.bg(p.accent_dim).border_1().border_color(ACCENT)
                })
                .when(!here && !selected, |d| d.hover(|s| s.bg(p.elev)))
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        this.row_menu = Some(crate::shell::views::state::RowMenu {
                            kind: crate::shell::views::state::MenuKind::Folder,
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
                        d.on_drag(
                            FolderDrag {
                                id: drag_folder_id,
                                name: drag_folder_name,
                            },
                            |drag, _, _, cx| {
                                cx.new(|_| FolderDragPreview {
                                    name: drag.name.clone(),
                                })
                            },
                        )
                        .on_drag_move(cx_drag.listener(
                            move |this, event: &gpui::DragMoveEvent<DriveDrag>, _, cx| {
                                if event.bounds.contains(&event.event.position) {
                                    let key = format!("tree:{move_hot_drive}");
                                    if this.drop_over.as_deref() != Some(key.as_str()) {
                                        this.drop_over = Some(key);
                                        this.drop_into = true;
                                        this.drop_after = false;
                                        cx.notify();
                                    }
                                }
                            },
                        ))
                        .on_drag_move(cx_drag.listener(
                            move |this, event: &gpui::DragMoveEvent<FolderDrag>, _, cx| {
                                if event.bounds.contains(&event.event.position) {
                                    let f = (event.event.position.y - event.bounds.top()).as_f32()
                                        / event.bounds.size.height.as_f32().max(1.0);
                                    let into = (0.3..=0.7).contains(&f);
                                    let after = f > 0.7;
                                    let key = format!("tree:{move_hot_folder}");
                                    if this.drop_over.as_deref() != Some(key.as_str())
                                        || this.drop_into != into
                                        || this.drop_after != after
                                    {
                                        this.drop_over = Some(key);
                                        this.drop_into = into;
                                        this.drop_after = after;
                                        cx.notify();
                                    }
                                }
                            },
                        ))
                        .can_drop(|value, _, _| value.is::<DriveDrag>() || value.is::<FolderDrag>())
                        .on_drop(cx_drag.listener(move |this, drag: &DriveDrag, _, cx| {
                            this.drop_over = None;
                            this.drop_into = false;
                            this.drop_after = false;
                            this.move_record_to(
                                drag.id.as_str(),
                                Some(drop_folder_target.to_string()),
                                cx,
                            );
                        }))
                        .on_drop(cx_drag.listener(
                            move |this, drag: &FolderDrag, _, cx| {
                                let into = this.drop_into;
                                let after = this.drop_after;
                                this.drop_over = None;
                                this.drop_into = false;
                                this.drop_after = false;
                                if into {
                                    this.move_record_to(
                                        drag.id.as_str(),
                                        Some(drop_folder_target2.to_string()),
                                        cx,
                                    );
                                } else {
                                    this.reorder_record(
                                        drag.id.as_str(),
                                        drop_folder_target2.as_str(),
                                        after,
                                        cx,
                                    );
                                }
                            },
                        ))
                    }
                })
                .when(dropped_here, |d| {
                    d.bg(p.accent_dim)
                        .border_1()
                        .border_color(ACCENT)
                        .when(app.drop_after, |d| d.border_b_2())
                        .when(!app.drop_into && !app.drop_after, |d| d.border_t_2())
                })
                .role(gpui::Role::Button)
                .aria_label(name.clone())
                .aria_selected(here)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.discard_drafts();
                        s.folder = Some(open_id.to_string());
                        s.selected = None;
                        s.editing_entry = None;
                    }
                    cx.notify();
                }))
                .when(row.kids, |d| {
                    d.child(
                        div()
                            .id(ElementId::Name(format!("fold-{id}").into()))
                            .debug_selector({
                                let id = id.clone();
                                move || format!("fold-{id}")
                            })
                            .h_full()
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(s) = this.boxes.session.as_mut()
                                    && !s.collapsed.remove(toggle_id.as_str())
                                {
                                    s.collapsed.insert(toggle_id.to_string());
                                }
                                cx.notify();
                            }))
                            .child(
                                gpui::svg()
                                    .data(include_bytes!("../../../assets/icons/chevron-right.svg"))
                                    .size(px(14.))
                                    .text_color(p.muted)
                                    .when(!folded, |icon| {
                                        icon.with_transformation(gpui::Transformation::rotate(
                                            gpui::radians(std::f32::consts::FRAC_PI_2),
                                        ))
                                    }),
                            ),
                    )
                })
                .when(!row.kids, |d| d.child(div().flex_none().w(px(14.))))
                .child(
                    div()
                        .mr(px(10.))
                        .child(theme::icon(Icon::Folder, 15., ACCENT)),
                )
                .child(ui::truncated(name.clone(), 15.0, p.text, false).flex_1())
                .child(
                    div()
                        .when(!selected, |d| d.invisible())
                        .group_hover("drive-tree-row", |d| d.visible())
                        .child(ui::icon_button(
                            row.edit_id.clone(),
                            Icon::Pencil,
                            p.muted,
                            13.0,
                            22.0,
                            true,
                            "Edit folder",
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.edit_folder(edit_id.as_str(), window, cx)
                            }),
                        )),
                )
                .child(
                    ui::text(row.count.to_string(), theme::SMALL, p.faint)
                        .ml(px(4.))
                        .relative()
                        .top(px(2.)),
                ),
        );
    }
    out.into_any_element()
}
