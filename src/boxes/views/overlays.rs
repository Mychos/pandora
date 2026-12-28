use gpui::{AnyElement, Context, Window};

use crate::shell::views::state::App;

use super::*;
pub fn overlays(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if app.screen == crate::boxes::domain::Screen::Main {
        if let Some(el) = crate::drive::views::new_entry_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::drive::views::editor_modal(app, window, cx) {
            out.push(el);
        }
        out.extend(crate::drive::views::folder_modals(app, window, cx));
        if let Some(el) = crate::drive::views::move_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::codes::views::create_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::codes::views::modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::codes::views::ways_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = brand_picker_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::entries::views::editor_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::entries::views::context_menu(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::generator::views::modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = crate::find::views::modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = trash_modal(app, window, cx) {
            out.push(el);
        }
        if let Some(el) = share_modal(app, window, cx) {
            out.push(el);
        }
    }
    if let Some(el) = crate::settings::views::general_modal(app, window, cx) {
        out.push(el);
    }
    if let Some(el) = confirm_modal(app, window, cx) {
        out.push(el);
    }
    if let Some(el) = dropdown_overlay(app, window, cx) {
        out.push(el);
    }
    if let Some(el) = crate::bridge::views::modal(app, window, cx) {
        out.push(el);
    }
    out
}
