use gpui::{AnyElement, Context, Window};
use pandora_core::shared::i18n::{t, tf};

use crate::shared::ui;
use crate::shell::views::state::App;

pub(crate) fn dropdown_overlay(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
) -> Option<AnyElement> {
    let (key, point) = app.dropdown?;
    let mut items: Vec<(String, bool, ui::DropdownPick<App>)> = Vec::new();
    match key {
        "url_rule" => {
            let current = app
                .boxes
                .session
                .as_ref()
                .and_then(|s| {
                    let id = s.selected.as_ref()?;
                    s.vault.logins.iter().find(|l| &l.id == id)
                })
                .map(|l| l.url_match)
                .unwrap_or_default();
            for rule in pandora_core::vault::matching::Rule::ALL {
                items.push((
                    rule.label().to_owned(),
                    rule == current,
                    Box::new(move |app, cx| {
                        if let Some(s) = app.boxes.session.as_mut()
                            && let Some(id) = s.selected.clone()
                            && let Some(login) = s.vault.logins.iter_mut().find(|l| l.id == id)
                        {
                            login.url_match = rule;
                            s.mark_dirty();
                        }
                        app.dropdown = None;
                        cx.notify();
                    }),
                ));
            }
        }
        "lock_after" => {
            let current = app.prefs.lock_after;
            for value in [0, 300, 600, 900, 1800] {
                let label = match value {
                    0 => t("Never").to_owned(),
                    s if s % 60 == 0 => tf("{count} minutes", &[("count", &(s / 60))]),
                    s => tf("{count} seconds", &[("count", &s)]),
                };
                items.push((
                    label,
                    value == current,
                    Box::new(move |app, cx| {
                        app.set_lock_after(value, cx);
                        app.dropdown = None;
                        cx.notify();
                    }),
                ));
            }
        }
        _ => return None,
    }
    let label = match key {
        "url_rule" => "URL rule",
        "lock_after" => t("Lock on inactivity"),
        _ => return None,
    };
    Some(ui::dropdown(
        label,
        app.focus.clone(),
        point,
        items,
        window,
        |app, cx| {
            app.dropdown = None;
            cx.notify();
        },
        cx,
    ))
}
