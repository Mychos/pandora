use gpui::Focusable as _;
use gpui::{Context, Window};
use pandora_core::vault::search;

use crate::boxes::domain::Tab;
use crate::find::domain::{FindState, Row, highlight};
use crate::shell::views::state::App;
impl App {
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != crate::boxes::domain::Screen::Main || self.boxes.session.is_none() {
            return;
        }
        self.find.open = true;
        self.find.query.clear();
        self.find.at = 0;
        self.find.needs_focus = true;
        self.find.reveal_selection = true;
        self.set_field("find_query", "", window, cx);
        if let Some(input) = self.fields.get("find_query") {
            input.update(cx, |state, cx| state.focus_handle(cx).focus(window, cx));
        }
        cx.notify();
    }

    pub fn ensure_find_rows(&mut self) {
        let Some(s) = self.boxes.session.as_ref() else {
            self.find.rows.clear();
            self.find.key = None;
            self.find.at = 0;
            return;
        };
        let fresh = self.find.key.as_ref().is_some_and(
            |(path, seq, revision, logins, otps, drive, folders, trash, query)| {
                path == &s.path
                    && *seq == s.vault.seq
                    && *revision == s.edit_version
                    && *logins == s.vault.logins.len()
                    && *otps == s.vault.otps.len()
                    && *drive == s.vault.drive.len()
                    && *folders == s.vault.folders.len()
                    && *trash == s.vault.trash.len()
                    && query == &self.find.query
            },
        );
        if !fresh {
            let hits = search::find(&s.vault, &self.find.query, &mut self.find_notes);
            self.find.rows = hits
                .into_iter()
                .map(|h| Row {
                    id: h.id().to_owned(),
                    name: h.name().to_owned(),
                    detail: h.detail.to_string(),
                    kind: h.kind(),
                    segments: highlight(h.name(), &self.find.query),
                })
                .collect();
            self.find.key = Some((
                s.path.clone(),
                s.vault.seq,
                s.edit_version,
                s.vault.logins.len(),
                s.vault.otps.len(),
                s.vault.drive.len(),
                s.vault.folders.len(),
                s.vault.trash.len(),
                self.find.query.clone(),
            ));
        }
        let len = self.find.rows.len();
        if self.find.at >= len {
            self.find.at = len.saturating_sub(1);
        }
    }

    pub fn find_move(&mut self, down: bool, len: usize) {
        if len == 0 {
            self.find.at = 0;
            return;
        }
        self.find.reveal_selection = true;
        if down {
            self.find.at = (self.find.at + 1).min(len - 1);
        } else {
            self.find.at = self.find.at.saturating_sub(1);
        }
    }

    pub fn find_choose(&mut self, rows: &[Row], window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = rows.get(self.find.at).cloned() else {
            return;
        };
        self.find = FindState::default();
        if let Some(kind) = row.kind {
            self.reveal_record(kind, &row.id, window, cx);
        } else {
            if let Some(s) = self.boxes.session.as_mut() {
                s.discard_drafts();
                s.tab = Tab::Drive;
                s.folder = Some(row.id.clone());
                s.selected = None;
                s.editing_entry = None;
            }
        }
        self.focus.focus(window, cx);
        cx.notify();
    }
}
