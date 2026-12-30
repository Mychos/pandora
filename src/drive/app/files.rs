use std::path::PathBuf;
use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::model::{File, now_secs};

use crate::boxes::domain::Screen;
use crate::shell::views::state::{App, BoxReply, Pick};
use pandora_core::shared::i18n::{t, tf};

impl App {
    pub fn add_file_paths(
        &mut self,
        paths: Vec<PathBuf>,
        folder: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let Some(session_path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            return;
        };
        self.set_status(t("Adding files…"), crate::boxes::domain::StatusKind::Info);
        let started = self.spawn_task("pandora-files", move || {
            let now = now_secs();
            let mut files = Vec::with_capacity(paths.len());
            let mut failed = None;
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
                files.push(entry);
            }
            let result = if files.is_empty()
                && let Some(error) = failed.take()
            {
                Err(error)
            } else {
                Ok((files, failed))
            };
            BoxReply::FilesAdded {
                path: session_path,
                result,
            }
        });
        if !started {
            self.fail("Could not start adding the files");
        }
        cx.notify();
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
