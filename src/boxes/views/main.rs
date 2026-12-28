use gpui::InteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::{Confirm, Tab};
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let tab = s.tab;
    let conflict = s.conflict;

    let mut root = div().size_full().flex().flex_col().min_h(px(0.0));
    if conflict {
        root = root.child(
            div()
                .w_full()
                .p(px(12.0))
                .flex_none()
                .border_1()
                .border_color(p.error)
                .bg(p.panel)
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_wrap()
                .child(ui::text(
                    t("box changed on disk — another device synced?"),
                    15.0,
                    p.error,
                ))
                .child(
                    ui::button(
                        "conflict-reload",
                        t("Reload theirs"),
                        None,
                        ui::Kind::Secondary,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.confirm = Some(Confirm::Reload);
                            cx.notify();
                        }),
                    )
                    .debug_selector(|| "conflict-reload".to_owned()),
                )
                .child(
                    ui::button(
                        "conflict-overwrite",
                        t("Overwrite with mine"),
                        None,
                        ui::Kind::Secondary,
                        true,
                        cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.boxes.session.as_mut() {
                                s.seen();
                                s.dirty = true;
                                s.immediate = true;
                            }
                            this.schedule_save(cx);
                            cx.notify();
                        }),
                    )
                    .debug_selector(|| "conflict-overwrite".to_owned()),
                )
                .child(
                    ui::button(
                        "conflict-keep",
                        t("Keep editing"),
                        None,
                        ui::Kind::Secondary,
                        true,
                        cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.boxes.session.as_mut() {
                                s.seen();
                            }
                            cx.notify();
                        }),
                    )
                    .debug_selector(|| "conflict-keep".to_owned()),
                ),
        );
    }
    if !compact {
        root = root.child(tabs(app, cx));
    }
    let content = match tab {
        Tab::Passwords => crate::entries::views::main(app, window, cx),
        Tab::Drive => crate::drive::views::main(app, window, cx),
        Tab::Codes => crate::codes::views::main(app, window, cx),
        Tab::Health => crate::health::views::main(app, window, cx),
        Tab::Settings => crate::settings::views::box_settings(app, window, cx),
    };
    root = root.child(div().w_full().flex_1().min_h(px(0.0)).child(content));
    root.into_any_element()
}
