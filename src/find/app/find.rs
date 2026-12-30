use std::sync::mpsc;

use gpui::Focusable as _;
use gpui::{Context, Window};
use pandora_core::vault::search;

use crate::boxes::domain::Tab;
use crate::find::domain::{FindKey, FindState, Row, highlight};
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

    fn find_key(&self) -> Option<FindKey> {
        let s = self.boxes.session.as_ref()?;
        Some((
            s.path.clone(),
            s.vault.seq,
            s.edit_version,
            s.vault.logins.len(),
            s.vault.otps.len(),
            s.vault.drive.len(),
            s.vault.folders.len(),
            s.vault.trash.len(),
            self.find.query.clone(),
        ))
    }

    pub fn ensure_find_rows(&mut self) {
        let Some(key) = self.find_key() else {
            self.find.rows.clear();
            self.find.key = None;
            self.find.at = 0;
            self.find.loading = false;
            return;
        };
        if self.find.key.as_ref() == Some(&key) {
            return;
        }
        if self.find_rx.is_some() {
            return;
        }
        if self.find.query.trim().is_empty() {
            self.find.rows.clear();
            self.find.key = Some(key);
            self.find.at = 0;
            self.find.loading = false;
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let vault = s.vault.clone();
        let query = self.find.query.clone();
        let mut cache = std::mem::take(&mut self.find_notes);
        let worker_key = key.clone();
        let worker_query = query.clone();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("pandora-find".into())
            .spawn(move || {
                let hits = search::find(&vault, &worker_query, &mut cache);
                let rows = hits
                    .into_iter()
                    .map(|h| Row {
                        id: h.id().to_owned(),
                        name: h.name().to_owned(),
                        detail: h.detail.to_string(),
                        kind: h.kind(),
                        segments: highlight(h.name(), &worker_query),
                    })
                    .collect();
                let _ = tx.send((worker_key, cache, rows));
            })
            .is_err()
        {
            return;
        }
        self.find.rows.clear();
        self.find.key = None;
        self.find.at = 0;
        self.find.loading = true;
        self.find_rx = Some(rx);
    }

    pub fn poll_find(&mut self) -> bool {
        let Some(rx) = self.find_rx.as_ref() else {
            return false;
        };
        let (key, cache, rows) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.find_rx = None;
                self.find.loading = false;
                return true;
            }
        };
        self.find_rx = None;
        self.find_notes = cache;
        self.find.loading = false;
        if self.find.open && self.find_key().as_ref() == Some(&key) {
            self.find.rows = rows;
            self.find.key = Some(key);
            let len = self.find.rows.len();
            if self.find.at >= len {
                self.find.at = len.saturating_sub(1);
            }
        }
        true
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
