use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;

use crate::boxes::domain::Tab;
use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::App;

pub fn new_entry_modal(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    let s = app.boxes.session.as_ref()?;
    if !s.show_new || s.tab != Tab::Drive {
        return None;
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(ui::dialog_header(
            t("New note or file"),
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.show_new = false;
                }
                cx.notify();
            }),
        ))
        .child(
            ui::button(
                "new-drive-note",
                t("Note"),
                Some(Icon::Note),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, window, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.show_new = false;
                    }
                    this.add_note(window, cx);
                }),
            )
            .w_full(),
        )
        .child(
            ui::button(
                "new-drive-file",
                t("File"),
                Some(Icon::Paperclip),
                ui::Kind::Secondary,
                true,
                cx.listener(|this, _, _, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.show_new = false;
                    }
                    this.pick_files(cx);
                }),
            )
            .w_full(),
        );
    Some(ui::overlay(
        "new-drive-entry",
        t("New note or file"),
        window,
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.show_new = false;
            }
            cx.notify();
        }),
        300.0,
        body.into_any_element(),
    ))
}
