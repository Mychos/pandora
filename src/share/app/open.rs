use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::share::{self};
use zeroize::Zeroizing;

use crate::shell::views::state::{App, BoxReply, Pick};

impl App {
    pub fn reset_share(&mut self) {
        self.share_job = self.share_job.wrapping_add(1);
        self.show_share = false;
        self.share_target = None;
        self.share_file = None;
        self.share_error = None;
        self.share_info = None;
        self.share_busy = false;
    }

    pub fn pick_share_file(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .add_filter("Pandora share", &["pandora", "share"])
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::ShareOpen, rx));
        cx.notify();
    }

    pub fn load_share_info(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.share_job = self.share_job.wrapping_add(1);
        let job = self.share_job;
        self.share_file = Some(path.clone());
        self.share_info = None;
        self.share_error = None;
        self.share_busy = false;
        self.show_share = true;
        let worker_path = path.clone();
        let started = self.spawn_task("pandora-share-info", move || {
            let result = std::fs::read(&worker_path)
                .map_err(|e| format!("Could not read the share: {e}"))
                .map(|bytes| share::info(&bytes));
            BoxReply::ShareInfo {
                job,
                path: worker_path,
                result,
            }
        });
        if !started {
            self.share_info = Some(Err("Could not read the share".to_owned()));
        }
        cx.notify();
    }

    pub fn open_share_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.share_busy {
            return;
        }
        let Some((path_of_session, identity)) = self
            .boxes
            .session
            .as_ref()
            .map(|s| (s.path.clone(), s.vault.share.clone()))
        else {
            self.share_error = Some("No box open".to_owned());
            cx.notify();
            return;
        };
        let passphrase = Zeroizing::new(self.field_value("share_passphrase", cx));
        let path = path.to_path_buf();
        self.share_job = self.share_job.wrapping_add(1);
        let job = self.share_job;
        self.share_error = None;
        self.share_busy = true;
        let started = self.spawn_task("pandora-share", move || {
            let result = (|| -> Result<pandora_core::shared::utils::import::Bundle, String> {
                let bytes =
                    std::fs::read(&path).map_err(|e| format!("Could not read the share: {e}"))?;
                share::open(
                    &bytes,
                    identity.as_ref(),
                    (!passphrase.is_empty()).then_some(passphrase.as_str()),
                )
            })();
            BoxReply::Shared {
                job,
                path: path_of_session,
                result,
            }
        });
        if !started {
            self.share_busy = false;
            self.share_error = Some("Could not open the share".to_owned());
        }
        cx.notify();
    }
}
