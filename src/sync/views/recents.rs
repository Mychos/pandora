use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::query::Query;
use crate::shared::theme::{self};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub(crate) fn recents(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let scroll_handle = ui::scroll_handle("sources-recents-scroll", window, cx);
    let overflows = scroll_handle.max_offset().y.as_f32() > 0.5;
    let list_handle = scroll_handle.clone();
    let view = cx.entity_id();
    cx.defer(move |cx| {
        if (list_handle.max_offset().y.as_f32() > 0.5) != overflows {
            cx.notify(view);
        }
    });
    let state = app.fields["recent_search"].clone();
    let q = Query::new(&app.auth.recent_search);
    let rows: Vec<_> = app
        .recents
        .iter()
        .filter(|r| q.is_empty() || q.matches(&r.label()) || q.matches(&r.path.to_string_lossy()))
        .collect();
    let mut list = div().w_full().flex().flex_col().gap(px(8.0));
    if rows.is_empty() {
        list = list.child(
            div()
                .py(px(if compact { 10.0 } else { 28.0 }))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                .child(ui::text(
                    t("no box files on this computer yet — open one above, or create one"),
                    12.5,
                    p.faint,
                )),
        );
    } else {
        for r in rows {
            let path = r.path.clone();
            let forget_path = r.path.clone();
            let label = r.label();
            let shown = r.path.display().to_string();
            let row_id = shown.clone();
            let debug_shown = shown.clone();
            let forget_id = format!("recent-forget-{shown}");
            list = list.child(
                div()
                    .id(ElementId::Name(format!("recent-{row_id}").into()))
                    .debug_selector(move || format!("recent-{debug_shown}"))
                    .w_full()
                    .h(px(46.0))
                    .px(px(11.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.hair)
                    .bg(p.panel)
                    .hover(|s| s.bg(p.elev))
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(format!("{label} {shown}"))
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_recent(&path, window, cx);
                        ui::restore_later(window, cx);
                    }))
                    .child(div().relative().top(px(1.0)).child(theme::icon(
                        theme::Icon::LockKeyhole,
                        15.0,
                        p.muted,
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .min_w(px(0.0))
                            .gap(px(4.5))
                            .pb(px(3.0))
                            .child(ui::truncated(label.clone(), 15.0, p.text, false))
                            .child(
                                div()
                                    .relative()
                                    .top(px(1.0))
                                    .child(ui::truncated(shown, 12.5, p.faint, false)),
                            ),
                    )
                    .child(ui::icon_button(
                        forget_id,
                        theme::Icon::X,
                        p.faint,
                        13.0,
                        24.0,
                        true,
                        t("forget from recents"),
                        cx.listener(move |this, _, _, cx| {
                            this.forget_recent(&forget_path, cx);
                        }),
                    )),
            );
        }
    }
    div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(ui::search_box("sources-search", &state, 32.0))
        .child(
            div()
                .relative()
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    div()
                        .id("sources-list")
                        .debug_selector(|| "sources-list".to_owned())
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll_handle)
                        .pr(px(if overflows { ui::SCROLL_SPACE } else { 0.0 }))
                        .child(div().w_full().child(list)),
                )
                .child(ui::scroll_fade(&scroll_handle, p.panel))
                .child(ui::scrollbar(
                    "sources-recents",
                    &scroll_handle,
                    0.0,
                    compact,
                    window,
                    cx,
                )),
        )
        .into_any_element()
}
