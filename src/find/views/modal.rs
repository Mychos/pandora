use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme;
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub fn modal(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Option<AnyElement> {
    if !app.find.open {
        return None;
    }
    let p = theme::palette();
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let row_h = if compact { 52.0 } else { 44.0 };
    let glyph = if compact { 18.0 } else { 15.0 };
    let state = app.fields["find_query"].clone();
    let scroll_handle = ui::scroll_handle("find-scroll", window, cx);
    let gutter = ui::gutter(&scroll_handle, cx);
    app.ensure_find_rows();
    if std::mem::take(&mut app.find.reveal_selection) {
        let height = scroll_handle.bounds().size.height.as_f32().max(row_h);
        let offset = -scroll_handle.offset().y.as_f32();
        let top = app.find.at as f32 * (row_h + 2.0);
        let next = offset.clamp((top + row_h - height).max(0.0), top);
        scroll_handle.set_offset(gpui::point(px(0.0), px(-next)));
    }
    let loading = app.find.loading || app.find_rx.is_some();
    let rows = &app.find.rows;
    let mut list = div()
        .id("find-list")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0));
    if rows.is_empty() {
        if app.find.query.trim().is_empty() {
            list = list.child(ui::empty(
                t("search the whole box"),
                t("names, users, addresses, notes, files and codes"),
            ));
        } else if loading {
            list = list.child(ui::loading_row(t("Searching…")));
        } else {
            list = list.child(ui::empty(t("nothing matches your search"), ""));
        }
    } else {
        for (index, row) in rows.iter().enumerate() {
            let icon = row
                .kind
                .map(theme::kind_icon)
                .unwrap_or(theme::Icon::Folder);
            let color = row.kind.map(theme::tag_color).unwrap_or(p.muted);
            let selected = index == app.find.at;
            let name = row.name.clone();
            let id = row.id.clone();
            let segments = row.segments.clone();
            list = list.child(
                div()
                    .id(ElementId::Name(format!("find-row-{index}").into()))
                    .debug_selector(move || format!("find-row-{index}"))
                    .w_full()
                    .flex_none()
                    .h(px(row_h))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .bg(if selected { p.accent_dim } else { p.panel })
                    .border_1()
                    .border_color(if selected { theme::ACCENT } else { p.hair })
                    .hover(move |s| s.bg(if selected { p.accent_dim } else { p.elev }))
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(name.clone())
                    .aria_selected(selected)
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.find.at = index;
                        let rows = std::mem::take(&mut this.find.rows);
                        this.find_choose(&rows, window, cx);
                        ui::restore_later(window, cx);
                    }))
                    .child(theme::icon(icon, glyph, color))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .when(segments.is_empty(), |d| {
                                        d.child(ui::text(name.clone(), 15.0, p.text))
                                    })
                                    .children(segments.into_iter().map(|(label, hit)| {
                                        ui::text(
                                            label,
                                            15.0,
                                            if hit { theme::ACCENT } else { p.text },
                                        )
                                        .whitespace_nowrap()
                                    })),
                            )
                            .when(compact && !row.detail.is_empty(), |d| {
                                d.child(ui::truncated(row.detail.clone(), 12.0, p.muted, false))
                            }),
                    )
                    .when(!compact && !row.detail.is_empty(), |d| {
                        d.child(
                            div()
                                .max_w(gpui::relative(0.38))
                                .min_w(px(0.0))
                                .child(ui::truncated(row.detail.clone(), 12.5, p.muted, false)),
                        )
                    })
                    .when(
                        row.kind == Some(pandora_core::vault::model::Kind::Login),
                        |d| {
                            use crate::entries::app::Secret;
                            let checked = app.copied.as_ref().is_some_and(|(entry, key, _)| {
                                *entry == id && *key == Secret::Password
                            });
                            d.child(
                                ui::icon_button(
                                    format!("find-copy-{index}"),
                                    if checked {
                                        theme::Icon::Check
                                    } else {
                                        theme::Icon::Copy
                                    },
                                    if checked { theme::ACCENT } else { p.muted },
                                    15.0,
                                    30.0,
                                    true,
                                    t("copy password"),
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.copy_secret(&id, Secret::Password, cx);
                                    }),
                                )
                                .debug_selector(move || format!("find-copy-{index}")),
                            )
                        },
                    ),
            );
        }
    }
    let body = div()
        .flex()
        .flex_col()
        .child(ui::dialog_header(
            t("Find anything"),
            cx.listener(|this, _, _, cx| {
                this.find = Default::default();
                cx.notify();
            }),
        ))
        .child(div().h(px(2.0)))
        .child(ui::search_box("find-search", &state, 36.0))
        .child(div().h(px(10.0)))
        .child(
            div()
                .relative()
                .w_full()
                .child(
                    div()
                        .id("find-scroll")
                        .w_full()
                        .max_h(px(360.0))
                        .overflow_y_scroll()
                        .track_scroll(&scroll_handle)
                        .pr(px(gutter))
                        .child(div().w_full().child(list)),
                )
                .child(ui::scrollbar(
                    "find",
                    &scroll_handle,
                    0.0,
                    compact,
                    window,
                    cx,
                )),
        );
    let body = body.when(!compact && !rows.is_empty(), |d| {
        d.child(div().mt(px(10.0)).child(ui::text(
            format!("↑ ↓     ↵  {}     Esc  {}", t("Open"), t("close")),
            12.5,
            p.muted,
        )))
    });
    Some(ui::overlay(
        "find",
        t("Find anything"),
        window,
        cx.listener(|this, _, _, cx| {
            this.find = Default::default();
            cx.notify();
        }),
        460.0,
        body.into_any_element(),
    ))
}
