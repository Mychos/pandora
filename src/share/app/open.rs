use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::share::{self};

use crate::shell::views::state::{App, BoxReply, Pick};

impl App {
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

    pub fn open_share_file(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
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
        let passphrase = self.field_value("share_passphrase", cx);
        let path = path.to_path_buf();
        self.share_error = None;
        let tx = self.task_tx.clone();
        let _ = std::thread::Builder::new()
            .name("pandora-share".into())
            .spawn(move || {
                let result = (|| -> Result<pandora_core::shared::utils::import::Bundle, String> {
                    let bytes = std::fs::read(&path)
                        .map_err(|e| format!("Could not read the share: {e}"))?;
                    share::open(
                        &bytes,
                        identity.as_ref(),
                        (!passphrase.is_empty()).then_some(passphrase.as_str()),
                    )
                })();
                let _ = tx.send(BoxReply::Shared {
                    path: path_of_session,
                    result,
                });
            });
        cx.notify();
    }
}
