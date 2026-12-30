use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::boxes::domain::{EntryPanel, Field};
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;
pub fn editor(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
    modal: bool,
) -> AnyElement {
    let p = theme::palette();
    if let Some(s) = app.boxes.session.as_mut() {
        App::ensure_entries(s);
    }
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(id) = s.selected.clone() else {
        return div().into_any_element();
    };
    let Some(login_index) = s.login_index(&id) else {
        return div().into_any_element();
    };
    let Some(login) = s.vault.logins.get(login_index) else {
        return div().into_any_element();
    };
    let record_name = login.name.clone();
    let kind = pandora_core::vault::model::Kind::Login;
    let brand = theme::brand_of(login);
    let url_rule = login.url_match;
    let name_state = app.fields["entry_name"].clone();
    let user_state = app.fields["entry_username"].clone();
    let url_state = app.fields["entry_url"].clone();
    let pass_state = app.fields["entry_password"].clone();
    let notes_state = app.areas["entry_notes"].clone();
    let pass_shown = s.shown(&id, Field::Password);
    let notes_shown = s.shown(&id, Field::Notes);
    let panel = app.entry_panel;
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let narrow_layout = compact || ui::viewport_width() - app.list_width < theme::BREAKPOINT;
    let viewport_width = window.viewport_size().width.as_f32();
    let content_width = if modal {
        if compact {
            viewport_width - 2.0 * theme::page(true) - ui::SCROLL_SPACE
        } else {
            520.0_f32.min(viewport_width - 70.0)
        }
    } else if compact {
        viewport_width - 2.0 * theme::page(true)
    } else {
        let pane = viewport_width - if app.list_hidden { 0.0 } else { app.list_width };
        pane - 78.0
    };
    let header = record_head(
        app,
        window,
        cx,
        &id,
        kind,
        brand,
        &name_state,
        modal || narrow_layout,
    );
    let tabs = panel_tabs(app, cx, panel, content_width < 440.0);
    let content = match panel {
        EntryPanel::Current => current_body(
            app,
            window,
            cx,
            &id,
            url_rule,
            &user_state,
            &url_state,
            &pass_state,
            &notes_state,
            pass_shown,
            notes_shown,
            content_width < 400.0,
        ),
        EntryPanel::Fields => fields_body(app, window, cx, &id, content_width),
        EntryPanel::Typing => typing_body(app, window, cx, &id),
    };

    if modal {
        let body = if compact {
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(header)
                .child(div().h(px(8.0)))
                .child(tabs)
                .child(div().h(px(12.0)))
                .child(content)
                .into_any_element()
        } else {
            let key = match panel {
                EntryPanel::Current => "entry-current-scroll",
                EntryPanel::Fields => "entry-fields-scroll",
                EntryPanel::Typing => "entry-typing-scroll",
            };
            let scroll_handle = ui::scroll_handle(key, window, cx);
            div()
                .flex()
                .flex_col()
                .w_full()
                .h(px(ui::editor_height(window, false)))
                .child(div().flex_none().child(header))
                .child(div().flex_none().py(px(10.0)).child(tabs))
                .child(ui::editor_scroll(key, scroll_handle, content, window, cx))
                .into_any_element()
        };
        ui::overlay(
            "entry-modal",
            record_name,
            window,
            cx.listener(|this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.discard_drafts();
                    s.selected = None;
                }
                cx.notify();
            }),
            520.0,
            body.into_any_element(),
        )
    } else if compact {
        let handle = ui::scroll_handle("entry-editor-pane", window, cx);
        div()
            .size_full()
            .bg(p.paper)
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .id("entry-editor-pane")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&handle)
                            .child(
                                div()
                                    .w_full()
                                    .min_h(gpui::relative(1.0))
                                    .p(px(theme::page(true)))
                                    .flex()
                                    .flex_col()
                                    .child(header)
                                    .child(div().h(px(8.0)))
                                    .child(tabs)
                                    .child(div().h(px(12.0)))
                                    .child(content),
                            ),
                    )
                    .child(ui::scrollbar(
                        "entry-editor-pane",
                        &handle,
                        ui::page_rail(theme::page(true)),
                        true,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    } else {
        let handle = ui::scroll_handle("entry-editor-pane", window, cx);
        let card = div()
            .w_full()
            .min_h(gpui::relative(1.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(p.hair)
            .bg(p.panel)
            .p(px(ui::card_padding(false)))
            .flex()
            .flex_col()
            .child(header)
            .child(div().h(px(12.0)))
            .child(tabs)
            .child(div().h(px(16.0)))
            .child(content);
        div()
            .size_full()
            .bg(p.paper)
            .py(px(theme::page(false)))
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .id("entry-editor-pane")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&handle)
                            .px(px(theme::page(false)))
                            .child(card),
                    )
                    .child(ui::scrollbar(
                        "entry-editor-pane",
                        &handle,
                        ui::page_rail(theme::page(false)),
                        false,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    }
}
