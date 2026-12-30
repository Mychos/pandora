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
        if is_note && let Err(e) = s.vault.ensure_note(id) {
            self.fail(e);
            return;
        }
        if self.audio.as_ref().is_some_and(|a| a.entry != id) {
            self.audio = None;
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
        if !is_note {
            self.load_preview(id, cx);
        }
        cx.notify();
    }

    pub fn sync_drive_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.boxes.session.as_ref().and_then(|s| {
            let id = s.editing_entry.as_ref()?;
            let it = s.vault.drive.iter().find(|e| e.id() == id)?;
            match it {
                Entry::Note(note) => {
                    let body = if note.loaded {
                        note.body.to_string()
                    } else {
                        s.vault
                            .note_text(note)
                            .map(|v| v.to_string())
                            .unwrap_or_default()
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
