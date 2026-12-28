use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::model::Entry;

use crate::drive::domain::{self as preview, CachedPreview};
use crate::shell::views::state::App;

impl App {
    pub fn load_preview(&mut self, id: &str, _cx: &mut Context<Self>) {
        if self.preview_rx.is_some() {
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(Entry::File(file)) = s.vault.drive.iter().find(|e| e.id() == id) else {
            return;
        };
        let key = preview::preview_key(file);
        if self
            .previews
            .get(id)
            .is_some_and(|cached| cached.key == key)
        {
            return;
        }
        let file = file.clone();
        let vault = s.vault.clone();
        let id = id.to_owned();
        let (tx, rx) = mpsc::channel::<(String, CachedPreview)>();
        std::thread::spawn(move || {
            let cached = preview::load_preview(&vault, &file);
            let _ = tx.send((id, cached));
        });
        self.preview_rx = Some(rx);
    }

    pub fn load_pdf_page(&mut self, id: &str, page: usize, cx: &mut Context<Self>) {
        if self.preview_rx.is_some() {
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(Entry::File(file)) = s.vault.drive.iter().find(|e| e.id() == id) else {
            return;
        };
        let file = file.clone();
        let vault = s.vault.clone();
        let id = id.to_owned();
        let (tx, rx) = mpsc::channel::<(String, CachedPreview)>();
        std::thread::spawn(move || {
            let cached = preview::load_pdf_page(&vault, &file, page);
            let _ = tx.send((id, cached));
        });
        self.preview_rx = Some(rx);
        cx.notify();
    }

    pub fn commit_pdf_page(&mut self, cx: &mut Context<Self>) {
        let text = self.field_value("pdf_page", cx);
        let Ok(number) = text.trim().parse::<usize>() else {
            return;
        };
        let Some(id) = self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.editing_entry.clone())
        else {
            return;
        };
        let pages = self
            .previews
            .get(&id)
            .and_then(|cached| match &cached.data {
                preview::Preview::Pdf { pages, .. } => Some(*pages),
                _ => None,
            });
        let Some(pages) = pages else {
            return;
        };
        let page = number.saturating_sub(1).min(pages.saturating_sub(1));
        self.load_pdf_page(&id, page, cx);
    }
}
