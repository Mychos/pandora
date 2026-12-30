use std::sync::mpsc;

use gpui::{Context, Window};
use pandora_core::vault::model::Entry;

use crate::boxes::domain::Field;
use crate::shell::views::state::App;

impl App {
    pub fn open_entry(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let same_entry = s.editing_entry.as_deref() == Some(id);
        if s.vault.folders.iter().any(|f| f.id == id) {
            s.discard_drafts();
            s.folder = Some(id.to_owned());
            s.selected = None;
            s.editing_entry = None;
            self.previews.clear();
            self.preview_rx = None;
            cx.notify();
            return;
        }
        let is_note = matches!(
            s.vault.drive.iter().find(|e| e.id() == id),
            Some(Entry::Note(_))
        );
        if self.audio.as_ref().is_some_and(|a| a.entry != id) {
            self.audio = None;
        }
        if self.audio_loading.as_deref().is_some_and(|a| a != id) {
            self.audio_loading = None;
            self.audio_rx = None;
        }
        if !same_entry {
            s.discard_drafts();
            self.pdf_zoom = 1.0;
            self.pdf_drag = None;
            self.previews.clear();
            self.preview_rx = None;
        }
        s.selected = Some(id.to_owned());
        s.editing_entry = Some(id.to_owned());
        self.sync_drive_fields(window, cx);
        if is_note {
            self.load_note_text(id, cx);
        } else {
            self.load_preview(id, cx);
        }
        cx.notify();
    }

    pub fn load_note_text(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(note) = s.vault.drive.iter().find_map(|e| match e {
            Entry::Note(note) if note.id == id => Some(note),
            _ => None,
        }) else {
            return;
        };
        if note.loaded || note.record.is_none() {
            return;
        }
        if self
            .note_rx
            .as_ref()
            .is_some_and(|(_, pending, _)| pending == id)
        {
            return;
        }
        let path = s.path.clone();
        let vault = s.vault.clone();
        let id = id.to_owned();
        let worker_id = id.clone();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("pandora-note".into())
            .spawn(move || {
                let result = vault
                    .drive
                    .iter()
                    .find_map(|entry| match entry {
                        Entry::Note(note) if note.id == worker_id => Some(note),
                        _ => None,
                    })
                    .ok_or_else(|| "No such note".to_owned())
                    .and_then(|note| vault.note_text(note));
                let _ = tx.send((worker_id, result));
            })
            .is_err()
        {
            return;
        }
        if self
            .note_error
            .as_ref()
            .is_some_and(|(failed, _)| failed == &id)
        {
            self.note_error = None;
        }
        self.note_rx = Some((path, id, rx));
        cx.notify();
    }

    pub fn poll_note(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((_, _, rx)) = self.note_rx.as_ref() else {
            return false;
        };
        let (id, result) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                let (path, id, _) = self.note_rx.take().unwrap();
                if self.boxes.session.as_ref().is_some_and(|s| s.path == path) {
                    self.note_error = Some((id, "The note could not be read".to_owned()));
                    self.pending_note_sync = true;
                }
                cx.notify();
                return true;
            }
        };
        let (path, pending, _) = self.note_rx.take().unwrap();
        if id != pending {
            return false;
        }
        let matches = self
            .boxes
            .session
            .as_mut()
            .filter(|s| s.path == path)
            .and_then(|s| {
                s.vault.drive.iter_mut().find_map(|entry| match entry {
                    Entry::Note(note) if note.id == id => Some(note),
                    _ => None,
                })
            });
        let Some(note) = matches else {
            return false;
        };
        match result {
            Ok(text) => {
                if !note.loaded {
                    let digest = note
                        .record
                        .as_ref()
                        .map_or_else(String::new, |record| record.digest.clone());
                    note.body = text.clone();
                    note.loaded = true;
                    if let Some(s) = self.boxes.session.as_mut() {
                        s.note_cache.insert(id.clone(), (digest, text));
                    }
                    if self
                        .note_error
                        .as_ref()
                        .is_some_and(|(failed, _)| failed == &id)
                    {
                        self.note_error = None;
                    }
                    self.pending_note_sync = true;
                }
            }
            Err(error) => {
                self.note_error = Some((id, error));
                self.pending_note_sync = true;
            }
        }
        cx.notify();
        true
    }

    pub fn sync_drive_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.boxes.session.as_ref().and_then(|s| {
            let id = s.editing_entry.as_ref()?;
            let it = s.vault.drive.iter().find(|e| e.id() == id)?;
            match it {
                Entry::Note(note) => {
                    let body = if note.loaded || note.record.is_none() {
                        note.body.to_string()
                    } else {
                        String::new()
                    };
                    Some((note.name.clone(), body, true, s.shown(id, Field::Notes)))
                }
                Entry::File(file) => Some((file.name.clone(), String::new(), false, true)),
            }
        });
        if let Some((name, body, is_note, shown)) = data {
            self.set_field("drive_name", &name, window, cx);
            if is_note {
                let body = if shown {
                    body
                } else {
                    crate::shared::ui::obscure(&body)
                };
                self.set_area("drive_body", &body, window, cx);
            }
        }
    }
}
