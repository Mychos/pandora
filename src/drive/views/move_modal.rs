use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme::{self, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub fn move_modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    let id = app.boxes.session.as_ref()?.moving_entry.clone()?;
    let p = theme::palette();
    if let Some(s) = app.boxes.session.as_mut() {
        crate::drive::app::ensure_tree(s);
    }
    let folders: Vec<_> = app
        .boxes
        .session
        .as_ref()
        .and_then(|s| s.drive_tree.as_ref())
        .map(|cache| {
            cache
                .all
                .iter()
                .map(|row| (row.depth, row.id.clone(), row.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    let current = app.boxes.session.as_ref().and_then(|s| {
        if let Some(folder) = s.vault.folders.iter().find(|f| f.id == id) {
            folder.parent.clone()
        } else {
            s.vault
                .drive
                .iter()
                .find(|e| e.id() == id)
                .and_then(|e| e.folder().map(str::to_owned))
        }
    });
    let mut list = div().flex().flex_col().gap(px(4.0)).w_full();
    if current.is_some() {
        let root_id = id.clone();
        list = list.child(
            div()
                .id("move-root")
                .w_full()
                .h(px(36.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(6.0))
                .hover(|s| s.bg(p.elev))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(t("top level"))
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.move_entry(&root_id, None, cx);
                    ui::restore_later(window, cx);
                }))
                .child(theme::icon(Icon::Up, 15.0, p.muted))
                .child(ui::text(t("top level"), 15.0, p.text)),
        );
    }
    for (depth, fid, name) in folders {
        if current.as_deref() == Some(fid.as_str()) {
            continue;
        }
        let item = id.clone();
        let aria = name.clone();
        list = list.child(
            div()
                .id(ElementId::Name(format!("move-{fid}").into()))
                .w_full()
                .h(px(36.0))
                .pl(px(10.0 + depth as f32 * 16.0))
                .pr(px(10.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(6.0))
                .hover(|s| s.bg(p.elev))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(aria)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.move_entry(&item, Some(fid.to_string()), cx);
                    ui::restore_later(window, cx);
                }))
                .child(theme::icon(Icon::Folder, 15.0, p.muted))
                .child(ui::text(name, 15.0, p.text)),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("Move to…"),
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.moving_entry = None;
                }
                cx.notify();
            }),
        ))
        .child(
            div()
                .id("move-scroll")
                .max_h(px(320.0))
                .overflow_y_scroll()
                .child(list),
        );
    Some(ui::overlay(
        "move-entry",
        t("Move to…"),
        window,
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.moving_entry = None;
            }
            cx.notify();
        }),
        340.0,
        body.into_any_element(),
    ))
}
