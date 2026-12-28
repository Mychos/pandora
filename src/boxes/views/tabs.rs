use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Tab;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

pub(crate) fn tabs(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let want = s.tab;
    let mut row = div()
        .id("box-pane-tabs")
        .relative()
        .w_full()
        .h(px(44.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(12.0))
        .bg(p.panel)
        .role(gpui::Role::TabList)
        .pl(px(12.0))
        .pr(px(12.0))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(1.0))
                .bg(p.hair),
        );
    for (index, (tab, icon, label)) in [
        (Tab::Passwords, Icon::Key, t("Passwords")),
        (Tab::Drive, Icon::Folder, t("Files")),
        (Tab::Codes, Icon::RefreshCw, t("Codes")),
        (Tab::Health, Icon::ShieldAlert, t("Review")),
    ]
    .into_iter()
    .enumerate()
    {
        let on = want == tab;
        let color = if on { p.text } else { p.muted };
        let tint = if on { ACCENT } else { p.muted };
        row = row.child(
            div()
                .id(ElementId::Name(format!("tab-{}", label).into()))
                .debug_selector(move || format!("tab-{}", label))
                .h_full()
                .when(index == 1 || index == 3, |d| d.ml(px(-1.0)))
                .px(px(14.0))
                .pt(px(3.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .border_b_2()
                .border_color(if on {
                    ACCENT
                } else {
                    theme::rgba(0x000000, 0.0)
                })
                .hover(|s| s.bg(p.wash))
                .cursor_pointer()
                .role(gpui::Role::Tab)
                .aria_label(label.to_owned())
                .aria_selected(on)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(4)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.boxes.pane(tab);
                    cx.notify();
                }))
                .child(theme::icon(icon, 15.0, tint))
                .child(ui::text(label, 15.0, color)),
        );
    }
    row = row.child(div().flex_1());
    let settings_on = want == Tab::Settings;
    row = row
        .child(
            div()
                .id("box-settings")
                .debug_selector(|| "box-settings".to_owned())
                .h_full()
                .pt(px(3.0))
                .w(px(43.0))
                .flex()
                .items_center()
                .justify_center()
                .border_b_2()
                .border_color(if settings_on {
                    ACCENT
                } else {
                    theme::rgba(0x000000, 0.0)
                })
                .hover(|s| s.bg(p.wash))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(t("Box settings"))
                .tooltip(ui::tip(t("Box settings")))
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.boxes.pane(Tab::Settings);
                    cx.notify();
                }))
                .child(theme::icon(Icon::Settings, 15.0, p.muted)),
        )
        .child(
            div()
                .id("box-lock")
                .debug_selector(|| "box-lock".to_owned())
                .h_full()
                .pt(px(3.0))
                .w(px(43.0))
                .flex()
                .items_center()
                .justify_center()
                .border_b_2()
                .border_color(theme::rgba(0x000000, 0.0))
                .hover(|s| s.bg(p.wash))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(t("Lock box"))
                .tooltip(ui::tip(t("Lock box")))
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(|this, _, _, cx| this.lock(cx)))
                .child(theme::icon(Icon::LockKeyhole, 15.0, p.error)),
        );
    row.into_any_element()
}
