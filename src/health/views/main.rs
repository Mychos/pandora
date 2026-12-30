use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;
use pandora_core::vault::health::Concern;

use crate::health::domain::{breach, describe, summary};
use crate::shared::theme;
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let breach_check = app.prefs.breach_check;
    let handle = ui::scroll_handle("health-scroll", window, cx);
    let Some(report) = app.health_report() else {
        let pad = theme::page(compact);
        return div()
            .size_full()
            .bg(p.paper)
            .flex()
            .flex_col()
            .pt(px(pad))
            .pb(px(pad))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .pl(px(pad))
                    .pr(px(pad))
                    .child(ui::strong(t("Review"), 18.0, p.text))
                    .child(div().h(px(10.0))),
            )
            .child(ui::loading_row(t("Reviewing the box…")))
            .into_any_element();
    };
    let breach_status = breach_check.then(|| breach(&app.breach));

    let pitch = 56.0 + 6.0;
    let scrolled = (-handle.offset().y.as_f32()).max(0.0);
    let visible = crate::shared::ui::visible_window(
        report.findings.len(),
        scrolled,
        window.viewport_size().height.as_f32(),
        pitch,
        2,
        80,
    );
    let (start, end) = visible.unwrap_or((0, report.findings.len()));
    let mut list = div().w_full().flex().flex_col().gap(px(6.0));
    if report.is_empty() {
        list = list.child(ui::empty(
            t("nothing to review"),
            t("every login and code looks fine"),
        ));
    } else {
        if start > 0 {
            list = list.child(div().w_full().h(px(start as f32 * pitch - 6.0)));
        }
        for (index, finding) in report
            .findings
            .iter()
            .enumerate()
            .skip(start)
            .take(end.saturating_sub(start))
        {
            let id = finding.id.clone();
            let kind = finding.kind;
            let color = match finding.concern {
                Concern::Breached(_) | Concern::Weak | Concern::Reused(_) | Concern::BrokenCode => {
                    p.error
                }
                _ => p.muted,
            };
            let reason = describe(&finding.concern);
            let label = format!("{}, {reason}", finding.name);
            list = list.child(
                div()
                    .id(ElementId::Name(format!("finding-{index}").into()))
                    .w_full()
                    .h(px(56.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.hair)
                    .bg(p.panel)
                    .hover(|s| s.bg(p.elev))
                    .cursor_pointer()
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.reveal_record(kind, &id, window, cx);
                        ui::restore_later(window, cx);
                    }))
                    .child(theme::icon(
                        theme::kind_icon(kind),
                        15.0,
                        theme::tag_color(kind),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w(px(0.0))
                            .flex_1()
                            .child(ui::truncated(finding.name.clone(), 15.0, p.text, true))
                            .child(ui::truncated(reason, 12.5, color, false)),
                    ),
            );
        }
        let after = report.findings.len().saturating_sub(end);
        if after > 0 {
            list = list.child(div().w_full().h(px(after as f32 * pitch - 6.0)));
        }
    }

    let pad = theme::page(compact);
    let head = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .pl(px(pad))
        .pr(px(pad))
        .child(ui::strong(t("Review"), 18.0, p.text))
        .child(ui::text(summary(&report), 12.5, p.muted))
        .when_some(breach_status, |d, status| {
            d.child(ui::text(status, 12.5, p.faint))
        })
        .child(div().h(px(10.0)));
    let content = div()
        .id("health-scroll")
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&handle)
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .pl(px(pad))
                .pr(px(pad))
                .child(div().w_full().flex().flex_col().child(list)),
        );
    div()
        .size_full()
        .bg(p.paper)
        .flex()
        .flex_col()
        .pt(px(pad))
        .pb(px(pad))
        .child(head)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(content)
                .child(
                    ui::scroll_fade(&handle, p.paper)
                        .left(px(pad))
                        .right(px(pad)),
                )
                .child(ui::scrollbar(
                    "health",
                    &handle,
                    ui::page_rail(pad),
                    compact,
                    window,
                    cx,
                )),
        )
        .into_any_element()
}
