use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};

use super::*;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::Ring as _;
pub(crate) fn pin_button(
    app: &App,
    window: &Window,
    side: f32,
    cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let stuck = cfg!(target_os = "linux") && !runtime::pinnable(window);
    let turned = app.prefs.on_top && !stuck;
    let color = if stuck {
        p.faint
    } else if turned {
        ACCENT
    } else {
        p.muted
    };
    let glyph: AnyElement = if turned {
        div()
            .relative()
            .top(px(1.5))
            .child(theme::icon(Icon::Pin, 12.0, color))
            .into_any_element()
    } else {
        gpui::img(theme::tinted_mask_png(
            include_bytes!("../../../assets/pin-lean.png"),
            "pin-lean",
            color,
        ))
        .w(px(16.0))
        .h(px(16.0))
        .flex_none()
        .into_any_element()
    };
    div()
        .id("bar-pin")
        .debug_selector(|| "bar-pin".to_owned())
        .w(px(side))
        .h(px(if crate::shared::ui::compact() {
            crate::shared::theme::NAV
        } else {
            28.0
        }))
        .flex()
        .items_center()
        .justify_center()
        .hover(|s| s.bg(p.hover))
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label("Keep on top")
        .child(glyph)
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(cx.listener(move |this, _, window, cx| {
            if stuck {
                this.set_status(
                    "This session does not let an app stay on top",
                    crate::boxes::domain::StatusKind::Info,
                );
            } else {
                this.prefs.on_top = !this.prefs.on_top;
                this.pinned_applied = Some(this.prefs.on_top);
                crate::settings::domain::save_async(&this.prefs);
                if let Err(e) = runtime::pin(window, this.prefs.on_top) {
                    eprintln!("Pandora pin: {e}");
                }
            }
            cx.notify();
        }))
        .into_any_element()
}
