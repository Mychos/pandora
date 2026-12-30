use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Screen;
use crate::shared::theme::{self};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub(crate) fn machine(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let sources = pandora_core::vault::store::sources_dir();
    let rows: Vec<_> = app
        .recents
        .iter()
        .filter(|r| !r.path.starts_with(&sources))
        .collect();
    let mut list = div().w_full().flex().flex_col().gap(px(8.0));
    if rows.is_empty() {
        if app.recents_loading {
            list = list.child(ui::loading_row(t("Loading recents…")));
        } else {
            list = list.child(ui::hint(t(
                "no box files on this computer yet — open one above, or create one",
            )));
        }
    }
    for r in rows {
        let path = r.path.clone();
        let forget_path = r.path.clone();
        let label = r.label();
        let shown = r.path.display().to_string();
        let row_id = shown.clone();
        let forget_id = format!("machine-forget-{shown}");
        let aria = format!("{label} {shown}");
        list = list.child(
            div()
                .id(gpui::ElementId::Name(format!("machine-{row_id}").into()))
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
                .aria_label(aria)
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
    let compact = ui::compact();
    let actions = div()
        .flex()
        .when(compact, |d| d.flex_col().gap(px(8.0)))
        .when(!compact, |d| d.flex_row().gap(px(8.0)))
        .w_full();
    let open = ui::button(
        "sources-open",
        t("Open a box file…"),
        Some(theme::Icon::Folder),
        ui::Kind::Secondary,
        true,
        cx.listener(|this, _, _, cx| this.pick_box_file(cx)),
    );
    let create = ui::button(
        "sources-new",
        t("Create a new box"),
        Some(theme::Icon::Plus),
        ui::Kind::Secondary,
        true,
        cx.listener(|this, _, _, cx| {
            this.screen = Screen::Welcome;
            cx.notify();
        }),
    );
    let actions = if compact {
        actions.child(open.w_full()).child(create.w_full())
    } else {
        actions.child(open.flex_1()).child(create.flex_1())
    };
    div()
        .w_full()
        .when(compact, |d| d.flex_1().min_h(px(0.0)))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(actions)
        .child(
            div()
                .id("machine-scroll")
                .w_full()
                .when(compact, |d| d.flex_1().min_h(px(0.0)))
                .when(!compact, |d| d.max_h(px(340.0)))
                .overflow_y_scroll()
                .child(list),
        )
        .into_any_element()
}
