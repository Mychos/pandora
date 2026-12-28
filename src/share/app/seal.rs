use std::path::PathBuf;

use gpui::Context;
use pandora_core::vault::model::now_secs;
use pandora_core::vault::share::{self, SealTo};

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::tf;

use super::*;
impl App {
    pub fn share_record(&mut self, id: &str, passphrase: &str, to: &str, cx: &mut Context<Self>) {
        let result = (|| -> Result<PathBuf, String> {
            let s = self
                .boxes
                .session
                .as_ref()
                .ok_or_else(|| "No box open".to_owned())?;
            let bundle = crate::share::app::bundle_for(&s.vault, id)?;
            let name = s
                .vault
                .any(id)
                .map(|it| it.name().to_owned())
                .unwrap_or_default();
            let bytes = if !passphrase.is_empty() {
                share::seal(
                    &bundle,
                    &s.vault.name,
                    &SealTo::Passphrase(passphrase),
                    now_secs(),
                )?
            } else if !to.trim().is_empty() {
                let key = share::public_array(to)?;
                share::seal(&bundle, &s.vault.name, &SealTo::Key(key), now_secs())?
            } else {
                return Err("Enter a recipient key or a passphrase".to_owned());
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
        match result {
            Ok(path) => {
                self.share_error = None;
                self.set_status(
                    tf("share saved to {path}", &[("path", &path.display())]),
                    StatusKind::Saved,
                );
                self.show_share = false;
                self.share_target = None;
                self.share_file = None;
            }
            Err(e) => self.share_error = Some(e),
        }
        cx.notify();
    }

    pub fn copy_share_key(&mut self, cx: &mut Context<Self>) {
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
