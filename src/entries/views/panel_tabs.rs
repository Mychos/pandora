use gpui::AnimationExt as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, div, px};

use crate::boxes::domain::EntryPanel;
use crate::shared::theme::{self, ACCENT};
use crate::shared::ui::Ring as _;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

pub(super) fn panel_tabs(
    _app: &mut App,
    cx: &mut Context<App>,
    panel: EntryPanel,
    tight: bool,
) -> AnyElement {
    let p = theme::palette();
    let mut row = div()
        .id("entry-panel-tabs")
        .relative()
        .flex()
        .items_end()
        .gap(px(if tight { 2.0 } else { 11.0 }))
        .h(px(44.0))
        .w_full()
        .role(gpui::Role::TabList);
    for (index, (kind, label)) in [
        (EntryPanel::Current, t("Current")),
        (EntryPanel::Fields, t("Fields")),
        (EntryPanel::Typing, t("Auto-type")),
    ]
    .into_iter()
    .enumerate()
    {
        let on = panel == kind;
        row = row.child(
            div()
                .id(ElementId::Name(format!("panel-{label}").into()))
                .debug_selector(move || format!("entry-panel-{index}"))
                .h_full()
                .px(px(if tight { 6.0 } else { 14.0 }))
                .pt(px(2.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(px(15.0))
                .text_color(if on { p.text } else { p.muted })
                .border_b_2()
                .border_color(theme::rgba(0x000000, 0.0))
                .relative()
                .hover(|s| s.bg(p.wash))
                .role(gpui::Role::Tab)
                .aria_label(label)
                .aria_selected(on)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(3)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.entry_panel = match kind {
                        EntryPanel::Current => EntryPanel::Current,
                        EntryPanel::Fields => EntryPanel::Fields,
                        EntryPanel::Typing => EntryPanel::Typing,
                    };
                    this.refresh_entry_fields(window, cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .when(kind == EntryPanel::Typing, |d| d.relative().left(px(1.0)))
                        .child(label)
                        .with_spring(
                            "tab-lift",
                            crate::shared::ui::motion::selection(on),
                            |el, amount| el.relative().top(px(-2.0 * amount)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(-2.0))
                        .h(px(2.0))
                        .rounded(px(1.0))
                        .bg(ACCENT)
                        .with_spring(
                            "tab-line",
                            crate::shared::ui::motion::selection(on),
                            |line, amount| {
                                let edge = gpui::relative((1.0 - amount) * 0.5);
                                line.left(edge).right(edge).opacity(amount.clamp(0.0, 1.0))
                            },
                        ),
                ),
        );
    }
    row.child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(1.0))
            .bg(p.hair),
    )
    .into_any_element()
}
