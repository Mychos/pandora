use std::sync::mpsc;

use gpui::{Context, Window};
use pandora_core::shared::i18n::t;

use crate::auth::domain::Side;
use crate::shell::views::state::{App, Pick, RecentsJob};
impl App {
    pub fn open_recent(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = path.display().to_string();
        self.auth.unlock_path = text.clone();
        self.set_field("unlock_path", &text, window, cx);
        self.enter_unlock(cx);
    }

    /// Forget a box from the Lists only: its file and its place in any open tab
    /// stay where they were.
    pub fn forget_recent(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        self.recents.retain(|recent| recent.path != path);
        let _ = self.recents_tx.send(RecentsJob::Forget(path.to_path_buf()));
        self.set_status(
            t("removed from recents"),
            crate::boxes::domain::StatusKind::Info,
        );
        cx.notify();
    }

    pub fn pick_box_file(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .add_filter("Pandora box", &["pandora"])
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::BoxFile, rx));
        cx.notify();
    }

    pub fn pick_keyfile(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::Keyfile(key), rx));
        cx.notify();
    }

    pub fn pick_save_path(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let current = self.field_value(key, cx);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let current = std::path::PathBuf::from(current.trim());
            let mut dialog = crate::shared::picker::FileDialog::new();
            if let Some(dir) = current.parent().filter(|dir| dir.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(name) = current.file_name().and_then(|name| name.to_str()) {
                dialog = dialog.set_file_name(name);
            }
            let paths = dialog.save_file().into_iter().collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::Keyfile(key), rx));
        cx.notify();
    }

    pub fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = side;
        cx.notify();
    }
}
