use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use crate::settings::domain as prefs;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn browsers_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let on = app.prefs.unlock_from_browser;
    let mut body = div().flex().flex_col().gap(px(10.0))
        .child(ui::checkbox("browser-open-check", on, t("Let a browser open a box on its own"), cx.listener(move |this, _, _, cx| {
            this.prefs.unlock_from_browser = !on;
            prefs::save_async(&this.prefs);
            cx.notify();
        })))
        .child(ui::text(
            if on {
                t("on — a browser can also open a box of its own, which means the master password is typed into the browser")
            } else {
                t("off — a browser reads the box you have open here and nothing else, and never opens one of its own")
            },
            12.5,
            p.muted,
        ))
        .child(ui::hint(if app.prefs.browsers.is_empty() {
            t("no browser is allowed yet — one that asks gets a prompt, and whatever you allow is listed on the window bar").to_owned()
        } else {
            t("the browsers you allow are listed on the window bar, with a way to take each back").to_owned()
        }));
    for (index, caller) in app.prefs.browsers.iter().enumerate() {
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(ui::text(caller.as_str(), 12.5, theme::palette().muted).flex_1())
                .child(ui::icon_button(
                    gpui::ElementId::Name(format!("browser-forget-{index}").into()),
                    Icon::Trash,
                    theme::palette().muted,
                    14.0,
                    24.0,
                    true,
                    "Forget",
                    cx.listener(move |this, _, _, cx| this.forget_browser(index, cx)),
                )),
        );
    }
    body.into_any_element()
}
