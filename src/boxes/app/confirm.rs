use gpui::Context;

use crate::boxes::domain::{Confirm, StatusKind};
use crate::shell::views::state::App;
use pandora_core::vault::model::now_secs;
use pandora_core::vault::store::{self};
impl App {
    pub fn apply_confirm(&mut self, confirm: Confirm, cx: &mut Context<Self>) {
        match confirm {
            Confirm::Entry(id) => {
                let mut moved = false;
                if let Some(s) = self.boxes.session.as_mut() {
                    if s.drafts.contains(&id) {
                        s.discard_draft(&id);
                    } else if s.vault.take(&id, now_secs()).is_some() {
                        s.last_delete = Some(id);
                        s.selected = None;
                        s.editing_entry = None;
                        s.mark_now();
                        moved = true;
                    }
                }
                if moved {
                    self.set_status("Entry moved to the trash", StatusKind::Saved);
                }
            }
            Confirm::Folder(id) => {
                if let Some(s) = self.boxes.session.as_mut() {
                    s.discard_drafts();
                    s.vault.folders.retain(|f| f.id != id);
                    for folder in s.vault.folders.iter_mut() {
                        if folder.parent.as_deref() == Some(id.as_str()) {
                            folder.parent = None;
                        }
                    }
                    for entry in s.vault.drive.iter_mut() {
                        if entry.folder().is_some_and(|f| f == id) {
                            entry.move_to(None);
                        }
                    }
                    if s.folder.as_deref() == Some(id.as_str()) {
                        s.folder = None;
                    }
                    s.selected = None;
                    s.editing_folder = None;
                    s.mark_now();
                }
            }
            Confirm::EmptyTrash => {
                if let Some(s) = self.boxes.session.as_mut() {
                    s.vault.empty_trash();
                    s.mark_now();
                }
                self.set_status("The trash is empty", StatusKind::Saved);
            }
            Confirm::RestoreVersion => self.restore_backup(cx),
            Confirm::Box => self.destroy_box(cx),
            Confirm::Reload => {
                if let Some(s) = self.boxes.session.as_ref() {
                    let path = s.path.clone();
                    let creds = s.creds.clone();
                    let tx = self.task_tx.clone();
                    let _ = std::thread::Builder::new()
                        .name("pandora-reload".into())
                        .spawn(move || {
                            let result = store::load(&path, &creds);
                            let _ = tx.send(crate::shell::views::state::BoxReply::Reloaded {
                                path,
                                result,
                            });
                        });
                }
            }
            Confirm::ExportCsv { .. } => self.export_csv(cx),
            Confirm::ExportFile { id, neutral } => self.export_file(&id, neutral, cx),
            Confirm::GithubErase => self.github_erase(cx),
        }
        self.confirm = None;
        cx.notify();
    }

    pub fn undo_delete(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.boxes.session.as_mut() else {
            return false;
        };
        let Some(id) = s.last_delete.take() else {
            return false;
        };
        if s.vault.restore(&id).is_some() {
            s.mark_now();
            cx.notify();
            true
        } else {
            false
        }
    }

    pub fn ask_delete(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(id) = s.selected.clone().or_else(|| s.editing_entry.clone()) else {
            return;
        };
        let confirm = if s.is_folder(&id) {
            Confirm::Folder(id)
        } else {
            Confirm::Entry(id)
        };
        self.confirm = Some(confirm);
        cx.notify();
    }
}
