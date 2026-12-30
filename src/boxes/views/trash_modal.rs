use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::boxes::domain::Confirm;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

pub(crate) fn trash_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    if !app.show_trash {
        return None;
    }
    let p = theme::palette();
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let scroll_handle = ui::scroll_handle("trash-scroll", window, cx);
    let gutter = ui::gutter(&scroll_handle, cx);
    let rows: Vec<_> = app
        .boxes
        .session
        .as_ref()
        .map(|s| {
            s.vault
                .trash
                .iter()
                .map(|it| {
                    let kind = it.record.kind();
                    (
                        it.record.id().to_owned(),
                        it.record.name().to_owned(),
                        ago(it.deleted),
                        theme::kind_icon(kind),
                        theme::tag_color(kind),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let empty = rows.is_empty();
    let mut list = div()
        .id("trash-scroll")
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full()
        .max_h(px(320.0))
        .overflow_y_scroll()
        .track_scroll(&scroll_handle)
        .pr(px(gutter));
    if rows.is_empty() {
        list = list.child(ui::empty(
            t("the trash is empty"),
            t("deleted records wait here"),
        ));
    }
    for (id, name, when, icon, color) in rows {
        let restore_id = id.clone();
        let del_id = id.clone();
        let erase = ui::icon_button(
            ElementId::Name(format!("trash-erase-{}", id.clone()).into()),
            Icon::Trash,
            p.error,
            14.0,
            26.0,
            true,
            "Erase",
            cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.vault.remove(&del_id);
                    s.mark_now();
                }
                cx.notify();
            }),
        );
        let restore = ui::button(
            "trash-restore",
            t("Restore"),
            None,
            ui::Kind::Secondary,
            true,
            cx.listener(move |this, _, window, cx| this.restore_trashed(&restore_id, window, cx)),
        );
        let row = if compact {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .w_full()
                        .child(theme::icon(icon, 15.0, color))
                        .child(ui::truncated(name, 15.0, p.text, false).flex_1())
                        .child(erase),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .w_full()
                        .child(ui::text(when, 12.5, p.faint))
                        .child(restore),
                )
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .child(theme::icon(icon, 15.0, color))
                .child(ui::truncated(name, 15.0, p.text, false).flex_1())
                .child(ui::text(when, 12.5, p.faint))
                .child(restore)
                .child(erase)
        };
        list = list.child(row);
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("Trash"),
            cx.listener(|this, _, _, cx| {
                this.show_trash = false;
                cx.notify();
            }),
        ))
        .child(div().relative().w_full().child(list).when(!empty, |d| {
            d.child(ui::scrollbar(
                "trash",
                &scroll_handle,
                0.0,
                compact,
                window,
                cx,
            ))
        }))
        .when(!rows_empty(app), |d| {
            d.child(div().flex().justify_end().child(ui::button(
                "trash-empty",
                t("Empty the trash"),
                Some(Icon::Trash),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| {
                    this.show_trash = false;
                    this.confirm = Some(Confirm::EmptyTrash);
                    cx.notify();
                }),
            )))
        });
    Some(ui::overlay(
        "trash",
        t("Trash"),
        window,
        cx.listener(|this, _, _, cx| {
            this.show_trash = false;
            cx.notify();
        }),
        380.0,
        body.into_any_element(),
    ))
}

fn rows_empty(app: &App) -> bool {
    app.boxes
        .session
        .as_ref()
        .is_none_or(|s| s.vault.trash.is_empty())
}

fn ago(secs: u64) -> String {
    let d = pandora_core::vault::model::now_secs().saturating_sub(secs);
    if d < 60 {
        tf("{n} s ago", &[("n", &d)])
    } else if d < 3600 {
        tf("{n} min ago", &[("n", &(d / 60))])
    } else if d < 86_400 {
        tf("{n} h ago", &[("n", &(d / 3600))])
    } else {
        tf("{n} d ago", &[("n", &(d / 86_400))])
    }
}
