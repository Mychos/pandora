use gpui::{Context, Window};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::model::{Login, Vault, now_secs};

use super::*;
use crate::boxes::domain::{EntryPanel, Field, StatusKind, Tab};
use crate::entries::domain::{Axis, EntryRow, Group, Projection};
use crate::shared::query::Query;
use crate::shared::theme;
use crate::shell::domain::Session;
use crate::shell::views::state::App;
use gpui::SharedString;
impl App {
    pub fn add_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = now_secs();
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        s.discard_drafts();
        let mut it = Login::new(now);
        it.name = t("New password").to_owned();
        let id = it.id.clone();
        s.vault.logins.push(it);
        s.drafts.insert(id.clone());
        s.edit_version = s.edit_version.wrapping_add(1);
        s.show(&id, Field::Notes, true);
        s.selected = Some(id);
        s.tab = Tab::Passwords;
        self.sync_login_fields(window, cx);
        cx.notify();
    }

    pub fn select_login(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut() {
            if s.selected.as_deref() != Some(id) {
                s.discard_drafts();
            }
            s.selected = Some(id.to_owned());
        }
        self.entry_panel = EntryPanel::Current;
        self.sync_login_fields(window, cx);
        cx.notify();
    }

    pub fn sync_login_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.boxes.session.as_ref().and_then(|s| {
            let id = s.selected.as_ref()?;
            let it = s.vault.logins.get(s.login_index(id)?)?;
            Some((
                it.name.clone(),
                it.username.clone(),
                it.url.clone(),
                it.password.to_string(),
                it.notes.to_string(),
                it.sequence.clone(),
                it.window.clone(),
                s.shown(id, Field::Notes),
            ))
        });
        if let Some((name, username, url, password, notes, sequence, window_title, notes_shown)) =
            data
        {
            self.set_field("entry_name", &name, window, cx);
            self.set_field("entry_username", &username, window, cx);
            self.set_field("entry_url", &url, window, cx);
            self.set_field("entry_password", &password, window, cx);
            let notes_display = if notes_shown {
                notes
            } else {
                crate::shared::ui::obscure(&notes)
            };
            self.set_area("entry_notes", &notes_display, window, cx);
            self.set_field("autotype_sequence", &sequence, window, cx);
            self.set_field("autotype_window", &window_title, window, cx);
        }
        if self.entry_panel == EntryPanel::Fields {
            self.sync_custom_fields(window, cx);
        }
    }

    pub fn copy_secret(&mut self, id: &str, secret: Secret, cx: &mut Context<Self>) {
        let text = self.boxes.session.as_ref().and_then(|s| {
            let it = s.vault.logins.iter().find(|i| i.id == id)?;
            Some(match secret {
                Secret::Username => it.username.clone(),
                Secret::Password => it.password.to_string(),
                Secret::Notes => it.notes.to_string(),
            })
        });
        let Some(text) = text else {
            return;
        };
        let label = match secret {
            Secret::Username => "username",
            Secret::Password => "password",
            Secret::Notes => "notes",
        };
        if text.is_empty() {
            self.set_status(
                tf("no {label} to copy", &[("label", &t(label))]),
                StatusKind::Info,
            );
            cx.notify();
            return;
        }
        self.copy_text(&text, cx);
        self.copied = Some((id.to_owned(), secret, std::time::Instant::now()));
        let message = match secret {
            Secret::Password => t("password copied").to_owned(),
            Secret::Username => tf("{label} copied", &[("label", &t(label))]),
            Secret::Notes => t("copied to clipboard").to_owned(),
        };
        self.set_status(message, StatusKind::Saved);
        cx.notify();
    }

    pub fn toggle_reveal(
        &mut self,
        id: &str,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut notes = None;
        if let Some(s) = self.boxes.session.as_mut() {
            let on = s.shown(id, field);
            s.show(id, field, !on);
            if field == Field::Notes {
                let text = s
                    .vault
                    .logins
                    .iter()
                    .find(|l| l.id == id)
                    .map(|l| l.notes.to_string())
                    .unwrap_or_default();
                notes = Some(if on {
                    crate::shared::ui::obscure(&text)
                } else {
                    text
                });
            }
        }
        if let Some(notes) = notes
            && let Some(state) = self.areas.get("entry_notes").cloned()
        {
            state.update(cx, |state, cx| {
                crate::shared::ui::replace_text(state, notes, window, cx);
            });
        }
        cx.notify();
    }

    pub fn refresh_entry_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.entry_panel {
            EntryPanel::Current | EntryPanel::Fields | EntryPanel::Typing => {
                self.sync_login_fields(window, cx)
            }
        }
    }

    pub fn ensure_entries(session: &mut Session) {
        let revision = session.edit_version;
        if session
            .entries
            .as_ref()
            .is_some_and(|cache| cache.revision == revision && cache.query == session.search)
        {
            return;
        }
        if session
            .entries
            .as_ref()
            .is_some_and(|cache| cache.query == session.search)
        {
            let fingerprint = login_fingerprint(&session.vault, !session.search.trim().is_empty());
            if session
                .entries
                .as_ref()
                .is_some_and(|cache| cache.fingerprint == fingerprint)
            {
                if let Some(cache) = session.entries.as_mut() {
                    cache.revision = revision;
                }
                return;
            }
        }
        let query = Query::new(&session.search);
        let blank = query.is_empty();
        let mut rows = Vec::new();
        let mut indices = Vec::new();
        for (index, login) in session.vault.logins.iter().enumerate() {
            if blank || login_matches(login, &query) {
                indices.push(index);
                let id = SharedString::from(login.id.clone());
                rows.push(EntryRow {
                    element_id: SharedString::from(format!("login-{}", login.id)),
                    user_button_id: SharedString::from(format!("user-{}", login.id)),
                    pass_button_id: SharedString::from(format!("pass-{}", login.id)),
                    aria: SharedString::from(format!("{} {}", login.name, login.username)),
                    id,
                    name: SharedString::from(login.name.clone()),
                    sub: SharedString::from(login.username.clone()),
                    brand: theme::brand_of(login),
                    has_pass: !login.password.is_empty(),
                });
            }
        }
        let fingerprint = login_fingerprint(&session.vault, !query.is_empty());
        let index = session
            .vault
            .logins
            .iter()
            .enumerate()
            .map(|(position, login)| (login.id.clone(), position))
            .collect();
        session.entries = Some(Projection {
            revision,
            fingerprint,
            query: session.search.clone(),
            rows,
            indices,
            index,
            groups: None,
        });
    }

    pub fn ensure_groups(session: &mut Session, axis: Axis) {
        Self::ensure_entries(session);
        if session
            .entries
            .as_ref()
            .and_then(|cache| cache.groups.as_ref())
            .is_some_and(|(cached_axis, _)| *cached_axis == axis)
        {
            return;
        }
        let no_user = t("no user");
        let no_site = t("no site");
        let Session { vault, entries, .. } = session;
        let Some(cache) = entries.as_mut() else {
            return;
        };
        let mut groups: Vec<Group> = Vec::new();
        let mut by_label: std::collections::HashMap<SharedString, usize> =
            std::collections::HashMap::new();
        for (row_index, login_index) in cache.indices.iter().copied().enumerate() {
            let login = &vault.logins[login_index];
            let (label, allow_brand) = match axis {
                Axis::Target => match login
                    .uris()
                    .find_map(|(url, _)| pandora_core::vault::matching::parse(url))
                {
                    Some(site) => {
                        let name = site.registrable.unwrap_or(site.host);
                        (name, true)
                    }
                    None => (no_site.to_owned(), false),
                },
                Axis::User => {
                    let user = login.username.trim().to_lowercase();
                    if user.is_empty() {
                        (no_user.to_owned(), false)
                    } else {
                        (user, false)
                    }
                }
            };
            if let Some(&index) = by_label.get(label.as_str()) {
                let group = &mut groups[index];
                group.rows.push(row_index);
                if group.brand.is_none() && allow_brand {
                    group.brand = theme::brand_of(login);
                }
            } else {
                let brand = allow_brand.then(|| theme::brand_of(login)).flatten();
                let element_id = SharedString::from(format!("node-{label}"));
                let label_shared = SharedString::from(label);
                by_label.insert(label_shared.clone(), groups.len());
                groups.push(Group {
                    label: label_shared,
                    element_id,
                    rows: vec![row_index],
                    brand,
                });
            }
        }
        groups.sort_by(|a, b| {
            let rank = |label: &str| {
                if label == no_user {
                    1
                } else if label == no_site {
                    2
                } else {
                    0
                }
            };
            rank(a.label.as_str())
                .cmp(&rank(b.label.as_str()))
                .then_with(|| a.label.as_str().cmp(b.label.as_str()))
        });
        cache.groups = Some((axis, groups));
    }
}

pub(super) fn login_matches(login: &Login, q: &Query) -> bool {
    q.matches(&login.name)
        || q.matches(&login.username)
        || login.uris().any(|(url, _)| q.matches(url))
        || q.matches(&login.notes)
}

fn login_fingerprint(vault: &Vault, include_notes: bool) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    vault.logins.len().hash(&mut hasher);
    for login in &vault.logins {
        login.id.hash(&mut hasher);
        login.name.hash(&mut hasher);
        login.username.hash(&mut hasher);
        login.url.hash(&mut hasher);
        for extra in &login.extra_urls {
            extra.url.hash(&mut hasher);
            (extra.rule as u8).hash(&mut hasher);
        }
        login.icon.hash(&mut hasher);
        login.password.is_empty().hash(&mut hasher);
        if include_notes {
            login.notes.as_str().hash(&mut hasher);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroizing;

    #[test]
    fn fingerprint_tracks_rows_but_not_password_content() {
        let mut vault = Vault::new("Test");
        let mut login = Login::new(1);
        login.id = "one".to_owned();
        login.name = "GitHub".to_owned();
        login.username = "ana".to_owned();
        login.password = Zeroizing::new("first-password".to_owned());
        login.notes = Zeroizing::new("note".to_owned());
        vault.logins.push(login);
        let base = login_fingerprint(&vault, false);
        vault.logins[0].password = Zeroizing::new("another-password".to_owned());
        assert_eq!(login_fingerprint(&vault, false), base);
        vault.logins[0].notes = Zeroizing::new("changed note".to_owned());
        assert_eq!(login_fingerprint(&vault, false), base);
        assert_ne!(login_fingerprint(&vault, true), base);
        vault.logins[0].name = "GitLab".to_owned();
        assert_ne!(login_fingerprint(&vault, false), base);
        vault.logins[0].password = Zeroizing::new(String::new());
        let empty = login_fingerprint(&vault, false);
        vault.logins[0].password = Zeroizing::new("x".to_owned());
        assert_ne!(login_fingerprint(&vault, false), empty);
    }
}
