use std::path::PathBuf;
use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::model::{Entry, File, now_secs};

use crate::boxes::domain::{Screen, StatusKind, Tab};
use crate::shell::views::state::{App, Pick};
use pandora_core::shared::i18n::{t, tf};

impl App {
    pub fn add_file_paths(
        &mut self,
        paths: Vec<PathBuf>,
        folder: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let now = now_secs();
        let mut added = 0usize;
        let mut failed: Option<String> = None;
        if let Some(s) = self.boxes.session.as_mut() {
            for path in paths {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into());
                let Ok(meta) = std::fs::metadata(&path) else {
                    failed = Some(tf(
                        "could not read {name}: file is unavailable",
                        &[("name", &name)],
                    ));
                    continue;
                };
                let mut entry = File::new_pending(name, path, meta.len(), false, now);
                entry.folder = folder.clone();
                s.vault.drive.push(Entry::File(entry));
                added += 1;
            }
            if added > 0 {
                s.tab = Tab::Drive;
                s.mark_now();
            }
        }
        if let Some(error) = failed {
            self.fail(error);
        }
        if added > 0 {
            if added == 1 {
                self.set_status(t("file added"), StatusKind::Saved);
            } else {
                self.set_status(tf("{n} files added", &[("n", &added)]), StatusKind::Saved);
            }
            cx.notify();
        }
    }

    pub fn pick_files(&mut self, cx: &mut Context<Self>) {
        let folder = self.boxes.session.as_ref().and_then(|s| s.folder.clone());
        self.pick_files_in(folder, cx);
    }

    pub fn pick_files_in(&mut self, folder: Option<String>, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::Files { folder }, rx));
        cx.notify();
    }

    pub fn drop_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.screen != Screen::Main || self.boxes.session.is_none() {
            return;
        }
        let folder = self.boxes.session.as_ref().and_then(|s| s.folder.clone());
        self.add_file_paths(paths, folder, cx);
    }
}
