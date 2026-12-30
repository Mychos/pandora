use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px, relative};
use pandora_core::shared::i18n::t;

use crate::auth::domain::Side;
use crate::auth::views::{top, wordmark};
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
pub fn sources(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let side = app.side;
    let scroll_handle = ui::scroll_handle("sources-scroll", window, cx);

    let picker = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(view_button(
            app,
            "sources-recents",
            None,
            theme::Icon::History,
            t("Recent boxes"),
            side == Side::Recents,
            cx.listener(|this, _, _, cx| this.set_side(Side::Recents, cx)),
        ))
        .child(view_button(
            app,
            "sources-machine",
            None,
            theme::Icon::Folder,
            t("Boxes on this machine"),
            side == Side::Machine,
            cx.listener(|this, _, _, cx| this.set_side(Side::Machine, cx)),
        ))
        .child(view_button(
            app,
            "sources-github",
            Some(theme::Brand::Github),
            theme::Icon::Folder,
            t("GitHub repos"),
            side == Side::Github,
            cx.listener(|this, _, _, cx| this.set_side(Side::Github, cx)),
        ));

    let content = div()
        .w_full()
        .max_w(px(if compact {
            (window.viewport_size().width.as_f32() - 2.0 * theme::page(true)).clamp(0.0, 440.0)
        } else {
            440.0
        }))
        .flex()
        .flex_col()
        .items_center()
        .pt(px(if compact { top(window) } else { 24.0 }))
        .pb(px(if compact { 14.0 } else { 24.0 }))
        .child(wordmark(window))
        .child(div().h(px(17.0)))
        .child(div().w_full().flex().justify_center().child(picker))
        .child(div().h(px(14.0)));

    if compact {
        return div()
            .id("compact-sources")
            .size_full()
            .overflow_y_scroll()
            .bg(p.paper)
            .flex()
            .justify_center()
            .px(px(theme::page(true)))
            .child(
                content.h_full().min_h(px(364.0)).child(
                    div()
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .flex()
                        .flex_col()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(p.hair)
                        .bg(p.panel)
                        .p(px(ui::card_padding(compact)))
                        .child(
                            div()
                                .w_full()
                                .flex_1()
                                .min_h(px(0.0))
                                .flex()
                                .flex_col()
                                .child(match side {
                                    Side::Recents => recents(app, window, cx),
                                    Side::Machine => machine(app, cx),
                                    Side::Github => github(app, cx),
                                }),
                        ),
                ),
            )
            .into_any_element();
    }

    let body: AnyElement = match side {
        Side::Recents => recents(app, window, cx),
        Side::Machine => machine(app, cx),
        Side::Github => github(app, cx),
    };
    let card_inner = div()
        .w_full()
        .h(px(if side == Side::Recents { 336.0 } else { 220.0 }))
        .flex()
        .flex_col()
        .child(body);
    let card = ui::card(card_inner);

    let content = content.child(div().w_full().child(card));

    div()
        .relative()
        .size_full()
        .bg(p.paper)
        .child(
            div()
                .id("sources-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .child(
                    div()
                        .w_full()
                        .min_h(relative(1.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .pl(px(theme::page(false)))
                        .pr(px(theme::page(false)))
                        .child(content),
                ),
        )
        .child(ui::scrollbar(
            "sources",
            &scroll_handle,
            ui::page_rail(theme::page(false)),
            compact,
            window,
            cx,
        ))
        .into_any_element()
}
