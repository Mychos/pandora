use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use crate::entries::domain::View;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub(super) fn head(app: &mut App, cx: &mut Context<App>, compact: bool) -> AnyElement {
    let _p = theme::palette();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let view = s.view;
    div()
        .flex()
        .items_center()
        .w_full()
        .h(px(if compact { 48.0 } else { 30.0 }))
        .pt(px(if compact { 0.0 } else { 2.0 }))
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(view_button(
                    "entries-list",
                    Icon::List,
                    t("List view"),
                    view == View::List,
                    compact,
                    cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.discard_drafts();
                            s.view = View::List;
                            s.selected = None;
                            s.at.clear();
                        }
                        this.prefs.view = View::List;
                        crate::settings::domain::save_async(&this.prefs);
                        cx.notify();
                    }),
                ))
                .child(view_button(
                    "entries-folders",
                    Icon::Folder,
                    t("Folders view"),
                    view == View::Folders,
                    compact,
                    cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.boxes.session.as_mut() {
                            s.discard_drafts();
                            s.view = View::Folders;
                            s.selected = None;
                            s.at.clear();
                        }
                        this.prefs.view = View::Folders;
                        crate::settings::domain::save_async(&this.prefs);
                        cx.notify();
                    }),
                )),
        )
        .child(div().flex_1())
        .child(ui::icon_button(
            "entries-new",
            Icon::Plus,
            ACCENT,
            15.0,
            28.0,
            true,
            t("New password"),
            cx.listener(|this, _, window, cx| this.add_login(window, cx)),
        ))
        .into_any_element()
}
