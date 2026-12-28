use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::{Screen, Tab};
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

#[allow(clippy::too_many_arguments)]
fn slot(
    id: ElementId,
    role: gpui::Role,
    icon: Icon,
    tint: gpui::Rgba,
    active: bool,
    enabled: bool,
    label: String,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let p = theme::palette();
    div()
        .id(id)
        .w(px(44.0))
        .h_full()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .when(!active, |d| d.hover(|s| s.bg(p.wash)))
        .when(active, |d| d.border_t_2().border_color(ACCENT))
        .role(role)
        .aria_label(label.clone())
        .aria_selected(active)
        .when(enabled, |d| {
            d.cursor_pointer()
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(move |event, window, cx| {
                    on_click(event, window, cx);
                    ui::restore_later(window, cx);
                })
        })
        .when(!enabled, |d| d.aria_disabled(true).opacity(0.5))
        .child(theme::icon(icon, 18.0, tint))
}

pub fn floor_nav(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let width = ui::viewport_width();
    // Keep six independent touch targets, giving up gaps before target width.
    let side = (width / 6.0).min(44.0);
    let margin = ((width - 6.0 * side) / 2.0).clamp(0.0, 16.0);
    let gap = ((width - 2.0 * margin - 6.0 * side) / 5.0).clamp(0.0, 10.0);
    let session = app.boxes.session.as_ref();
    let want = session.map(|s| s.tab);
    let screen = app.screen;
    let mut row = div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(theme::NAV))
        .bg(p.panel)
        .border_t_1()
        .border_color(p.hair)
        .occlude();

    if session.is_some() {
        let settings_on = screen == Screen::Main && want == Some(Tab::Settings);
        row = row.child(
            slot(
                ElementId::Name("floor-settings".into()),
                gpui::Role::Button,
                Icon::Settings,
                if settings_on { ACCENT } else { p.muted },
                settings_on,
                true,
                t("Box settings").to_owned(),
                cx.listener(|this, _, _, cx| {
                    this.boxes.pane(Tab::Settings);
                    this.screen = Screen::Main;
                    cx.notify();
                }),
            )
            .absolute()
            .w(px(side))
            .left(px(margin))
            .top_0(),
        );

        let panes_left = (width - 4.0 * side - 3.0 * gap) / 2.0;
        let mut panes = div()
            .absolute()
            .left(px(panes_left))
            .top_0()
            .h_full()
            .flex()
            .gap(px(gap))
            .occlude();
        for (pane, icon, label) in [
            (Tab::Passwords, Icon::Key, t("Passwords")),
            (Tab::Drive, Icon::Folder, t("Files")),
            (Tab::Codes, Icon::RefreshCw, t("Codes")),
        ] {
            let on = screen == Screen::Main && want == Some(pane);
            panes = panes.child(
                slot(
                    ElementId::Name(format!("floor-{label}").into()),
                    gpui::Role::Tab,
                    icon,
                    if on { ACCENT } else { p.muted },
                    on,
                    true,
                    label.to_owned(),
                    cx.listener(move |this, _, _, cx| {
                        this.boxes.pane(pane);
                        this.screen = Screen::Main;
                        cx.notify();
                    }),
                )
                .w(px(side)),
            );
        }
        row = row.child(panes);

        row = row.child(
            slot(
                ElementId::Name("floor-lock".into()),
                gpui::Role::Button,
                Icon::LockKeyhole,
                p.error,
                false,
                true,
                t("Lock box").to_owned(),
                cx.listener(|this, _, _, cx| this.lock(cx)),
            )
            .absolute()
            .w(px(side))
            .right(px(margin + side + gap))
            .top_0(),
        );
    }

    let can = crate::shell::views::can_back(app);
    row = row.child(
        slot(
            ElementId::Name("floor-back".into()),
            gpui::Role::Button,
            Icon::Back,
            p.muted,
            false,
            can,
            "Back".to_owned(),
            cx.listener(|this, _, _, cx| {
                if !this.back(cx) && this.screen != Screen::Sources {
                    this.screen = Screen::Sources;
                    cx.notify();
                }
            }),
        )
        .absolute()
        .w(px(side))
        .right(px(margin))
        .top_0(),
    );

    row.into_any_element()
}
