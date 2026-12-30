use std::path::PathBuf;

use gpui::Context;
use pandora_core::vault::model::now_secs;
use pandora_core::vault::share::{self, SealTo};
use zeroize::Zeroizing;

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::{App, BoxReply};

use super::*;
impl App {
    pub fn share_record(&mut self, id: &str, passphrase: &str, to: &str, cx: &mut Context<Self>) {
        if self.share_busy {
            return;
        }
        if passphrase.is_empty() && to.trim().is_empty() {
            self.share_error = Some("Enter a recipient key or a passphrase".to_owned());
            cx.notify();
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            self.share_error = Some("No box open".to_owned());
            cx.notify();
            return;
        };
        let vault = s.vault.clone();
        let box_name = s.vault.name.clone();
        let id = id.to_owned();
        let passphrase = Zeroizing::new(passphrase.to_owned());
        let to = to.trim().to_owned();
        self.share_job = self.share_job.wrapping_add(1);
        let job = self.share_job;
        self.share_error = None;
        self.share_busy = true;
        let started = self.spawn_task("pandora-share", move || {
            let result = (|| -> Result<PathBuf, String> {
                let bundle = crate::share::app::bundle_for(&vault, &id)?;
                let name = vault
                    .any(&id)
                    .map(|it| it.name().to_owned())
                    .unwrap_or_default();
                let bytes = if !passphrase.is_empty() {
                    share::seal(
                        &bundle,
                        &box_name,
                        &SealTo::Passphrase(passphrase.as_str()),
                        now_secs(),
                    )?
                } else {
                    let key = share::public_array(&to)?;
                    share::seal(&bundle, &box_name, &SealTo::Key(key), now_secs())?
                };
                let dir = download_dir();
                let file: String = name
                    .chars()
                    .flat_map(char::to_lowercase)
                    .map(|c| if c.is_alphanumeric() { c } else { '-' })
                    .collect();
                let file = file.trim_matches('-');
                let file = if file.is_empty() {
                    format!(
                        "pandora-share-{}",
                        &pandora_core::vault::crypto::digest(id.as_bytes())[..8]
                    )
                } else {
                    file.to_owned()
                };
                let path = dir.join(format!("{file}.{}", share::EXT));
                pandora_core::vault::store::write_private(&path, &bytes)?;
                Ok(path)
            })();
            BoxReply::Sealed { job, result }
        });
        if !started {
            self.share_busy = false;
            self.share_error = Some("Could not seal the share".to_owned());
        }
        cx.notify();
    }

    pub fn copy_share_key(&mut self, cx: &mut Context<Self>) {
        if self.share_busy {
            return;
        }
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let text = s.vault.share_key().public_text();
        s.mark_dirty();
        self.copy_text(&text, cx);
        self.set_status(
            "Share key copied — hand it to whoever will send you a record",
            StatusKind::Saved,
        );
        cx.notify();
    }
}
