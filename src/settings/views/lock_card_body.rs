use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::{t, tf};

use crate::shared::theme::{self};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
pub(crate) fn lock_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let current = app.prefs.lock_after;
    let open = app
        .dropdown
        .as_ref()
        .is_some_and(|(key, _)| *key == "lock_after");
    let label = match current {
        0 => t("Never").to_owned(),
        s if s % 60 == 0 => tf("{count} minutes", &[("count", &(s / 60))]),
        s => tf("{count} seconds", &[("count", &s)]),
    };
    div().flex().flex_col().gap(px(10.0))
        .child(
            div().id("lock-select").w_full().h(px(36.0)).px(px(12.0)).flex().items_center().justify_between()
                .rounded(px(6.0)).bg(p.elev).cursor_pointer().hover(|s| s.bg(p.hover))
                .role(gpui::Role::Button)
                .aria_label(t("Lock on inactivity"))
                .aria_expanded(open)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(
                    cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                        let open = this
                            .dropdown
                            .as_ref()
                            .is_some_and(|(key, _)| *key == "lock_after");
                        this.dropdown = if open {
                            None
                        } else {
                            Some(("lock_after", event.position()))
                        };
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(ui::text(label, 15.0, p.text))
                .child(theme::combo_arrow()),
        )
        .child(ui::hint(t("Uses system-wide inactivity when available; Pandora and approved-browser activity count too. Detected session locks and sleep always lock. Never disables only the idle timer.")))
        .into_any_element()
}
