use gpui::{Context, Window};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::{Folder, now_secs};
use pandora_core::vault::tree;

use crate::boxes::domain::{NewFolder, StatusKind};
use crate::shell::views::state::App;

impl App {
    pub fn new_drive_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let parent = s
            .selected
            .as_ref()
            .filter(|id| s.is_folder(id))
            .or(s.folder.as_ref())
            .cloned();
        self.new_folder(parent, window, cx);
    }

    pub fn new_folder(
        &mut self,
        parent: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        if let Some(id) = &parent {
            s.collapsed.remove(id);
        }
        let name = t("New folder").to_owned();
        s.new_folder = Some(NewFolder {
            parent,
            name: name.clone(),
        });
        self.set_field("folder_name", &name, window, cx);
        cx.notify();
    }

    pub fn confirm_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.field_value("folder_name", cx);
        let fallback = t("New folder");
        let name = if name.trim().is_empty() {
            fallback
        } else {
            name.trim()
        };
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(pending) = s.new_folder.take() else {
            return;
        };
        let folder = Folder::new(name, pending.parent, now_secs());
        let id = folder.id.clone();
        s.vault.folders.push(folder);
        s.mark_now();
        self.set_field("folder_name", "", window, cx);
        if let Some(s) = self.boxes.session.as_mut() {
            s.selected = Some(id);
        }
        cx.notify();
    }

    pub fn edit_folder(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(f) = s.vault.folders.iter().find(|f| f.id == id) else {
            return;
        };
        let name = f.name.clone();
        s.editing_folder = Some(id.to_owned());
        self.set_field("folder_name", &name, window, cx);
        cx.notify();
    }

    pub fn confirm_edit_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.field_value("folder_name", cx).trim().to_owned();
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(id) = s.editing_folder.take() else {
            return;
        };
        if let Some(f) = s.vault.folders.iter_mut().find(|f| f.id == id)
            && !name.is_empty()
        {
            f.name = name;
            f.modified = now_secs();
            s.mark_now();
        }
        self.set_field("folder_name", "", window, cx);
        cx.notify();
    }

    pub fn move_entry(&mut self, id: &str, dest: Option<String>, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        if s.vault.folders.iter().any(|f| f.id == id) {
            if tree::below(&s.vault, id, dest.as_deref()) {
                self.fail("A folder cannot move inside itself");
                return;
            }
            if let Some(f) = s.vault.folders.iter_mut().find(|f| f.id == id) {
                f.parent = dest;
                f.modified = now_secs();
            }
        } else if let Some(mut it) = s.vault.any_mut(id) {
            it.move_to(dest);
            it.touched(now_secs());
        }
        s.moving_entry = None;
        s.selected = None;
        s.commit_now(id);
        self.set_status("Moved", StatusKind::Saved);
        cx.notify();
    }

    pub fn move_record_to(&mut self, id: &str, dest: Option<String>, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        if s.vault.folders.iter().any(|f| f.id == id) {
            if tree::below(&s.vault, id, dest.as_deref()) {
                self.fail("A folder cannot move inside itself");
                return;
            }
            if let Some(f) = s.vault.folders.iter_mut().find(|f| f.id == id) {
                f.parent = dest;
                f.modified = now_secs();
            }
        } else if s.vault.drive.iter().any(|e| e.id() == id) {
            if let Some(mut it) = s.vault.any_mut(id) {
                it.move_to(dest);
                it.touched(now_secs());
            }
        } else {
            return;
        }
        s.moving_entry = None;
        s.commit_now(id);
        self.set_status("Moved", StatusKind::Saved);
        cx.notify();
    }
}
