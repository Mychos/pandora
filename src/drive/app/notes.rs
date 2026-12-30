use gpui::{Context, Window};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::{Entry, Note, now_secs};

use crate::boxes::domain::{Field, Tab};
use crate::shell::views::state::App;

impl App {
    pub fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.boxes.session.as_ref().and_then(|s| s.folder.clone());
        self.add_note_in(folder, window, cx);
    }

    pub fn add_note_in(
        &mut self,
        folder: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        s.discard_drafts();
        let mut it = Note::new(now_secs());
        it.name = t("New note").to_owned();
        it.folder = folder;
        it.loaded = true;
        let id = it.id.clone();
        s.vault.drive.push(Entry::Note(it));
        s.drafts.insert(id.clone());
        s.edit_version = s.edit_version.wrapping_add(1);
        s.show(&id, Field::Notes, true);
        s.selected = Some(id.clone());
        s.editing_entry = Some(id);
        s.tab = Tab::Drive;
        self.sync_drive_fields(window, cx);
        cx.notify();
    }

    pub fn toggle_notes(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(notes) = self.boxes.session.as_mut().and_then(|s| {
            let loaded = s.vault.drive.iter().find_map(|e| match e {
                Entry::Note(note) if note.id == id => Some(note.loaded || note.record.is_none()),
                _ => None,
            });
            if loaded != Some(true) {
                return None;
            }
            let on = s.shown(id, Field::Notes);
            s.show(id, Field::Notes, !on);
            let text = s
                .vault
                .drive
                .iter()
                .find(|e| e.id() == id)
                .and_then(|e| match e {
                    Entry::Note(note) => Some(note.body.to_string()),
                    Entry::File(_) => None,
                })
                .unwrap_or_default();
            Some(if on {
                crate::shared::ui::obscure(&text)
            } else {
                text
            })
        }) else {
            return;
        };
        if let Some(state) = self.areas.get("drive_body").cloned() {
            state.update(cx, |state, cx| {
                crate::shared::ui::replace_text(state, notes, window, cx);
            });
        }
        cx.notify();
    }
}
