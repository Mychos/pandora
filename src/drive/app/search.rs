use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::model::Entry;

use crate::drive::domain::DriveKind;
use crate::shell::views::state::App;

impl App {
    pub fn request_file_kinds(&mut self) {
        if self.kinds_rx.is_some() {
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(cache) = s.drive_cache.as_ref() else {
            return;
        };
        let mut ids: Vec<String> = cache
            .rows
            .iter()
            .filter_map(|row| match row.kind {
                DriveKind::File(_) => Some(row.id.as_str().to_owned()),
                _ => None,
            })
            .collect();
        if let Some(id) = s.editing_entry.as_ref()
            && !ids.contains(id)
            && s.vault
                .drive
                .iter()
                .any(|entry| entry.id() == id && matches!(entry, Entry::File(_)))
        {
            ids.push(id.clone());
        }
        let mut files = Vec::new();
        for id in ids {
            let Some(&i) = cache.index.get(&id) else {
                continue;
            };
            if cache.kinds[i].get().is_some() {
                continue;
            }
            if let Some(Entry::File(file)) = s.vault.drive.get(i) {
                files.push((id, file.clone()));
            }
        }
        if files.is_empty() {
            return;
        }
        let path = s.path.clone();
        let vault = s.vault.clone();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("pandora-kinds".into())
            .spawn(move || {
                let mut kinds = Vec::with_capacity(files.len());
                for (id, file) in files {
                    let kind = match vault.read_prefix(&file, crate::drive::domain::TEXT_LIMIT) {
                        Ok(bytes) => crate::drive::domain::file_kind(&file.name, &bytes),
                        Err(_) => crate::drive::domain::file_kind_by_name(&file.name),
                    };
                    kinds.push((id, kind));
                }
                let _ = tx.send((path, kinds));
            })
            .is_err()
        {
            return;
        }
        self.kinds_rx = Some(rx);
    }

    pub fn poll_file_kinds(&mut self) -> bool {
        let Some(rx) = self.kinds_rx.as_ref() else {
            return false;
        };
        let (path, kinds) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.kinds_rx = None;
                return true;
            }
        };
        self.kinds_rx = None;
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path)
            && let Some(cache) = s.drive_cache.as_mut()
        {
            let mut changed = false;
            for (id, kind) in kinds {
                if let Some(&i) = cache.index.get(&id)
                    && cache.kinds[i].set(kind).is_ok()
                {
                    changed = true;
                }
            }
            if !changed {
                return false;
            }
        }
        true
    }

    pub fn request_drive_notes(&mut self, cx: &mut Context<Self>) {
        if self.drive_search_rx.is_some() {
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        if s.search.trim().is_empty() {
            return;
        }
        let missing: Vec<_> = s
            .vault
            .drive
            .iter()
            .filter_map(|entry| match entry {
                Entry::Note(note) if !note.loaded && note.record.is_some() => {
                    let digest = note
                        .record
                        .as_ref()
                        .map_or("", |record| record.digest.as_str());
                    let fresh = s
                        .note_cache
                        .get(&note.id)
                        .is_some_and(|(kept, _)| kept == digest);
                    (!fresh).then(|| note.clone())
                }
                _ => None,
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        let path = s.path.clone();
        let vault = s.vault.clone();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("pandora-drive-search".into())
            .spawn(move || {
                let mut notes = Vec::with_capacity(missing.len());
                for note in missing {
                    let digest = note
                        .record
                        .as_ref()
                        .map_or_else(String::new, |record| record.digest.clone());
                    let text = vault.note_text(&note).unwrap_or_default();
                    notes.push((note.id, digest, text));
                }
                let _ = tx.send((path, notes));
            })
            .is_err()
        {
            return;
        }
        self.drive_search_rx = Some(rx);
        cx.notify();
    }

    pub fn poll_drive_search(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.drive_search_rx.as_ref() else {
            return false;
        };
        let (path, notes) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.drive_search_rx = None;
                cx.notify();
                return true;
            }
        };
        self.drive_search_rx = None;
        let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) else {
            cx.notify();
            return true;
        };
        let mut changed = false;
        for (id, digest, text) in notes {
            let current = s.vault.drive.iter().find_map(|entry| match entry {
                Entry::Note(note) if note.id == id => {
                    note.record.as_ref().map(|record| record.digest.as_str())
                }
                _ => None,
            });
            if current != Some(digest.as_str()) {
                continue;
            }
            let same = s
                .note_cache
                .get(&id)
                .is_some_and(|(kept, cached)| kept == &digest && cached.as_str() == text.as_str());
            if !same {
                s.note_cache.insert(id, (digest, text));
                changed = true;
            }
        }
        if changed {
            s.drive_cache = None;
        }
        cx.notify();
        true
    }
}
