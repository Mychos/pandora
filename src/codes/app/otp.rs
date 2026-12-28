use gpui::{Context, Window};
use pandora_core::vault::model::now_secs;
use pandora_core::vault::totp;

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::App;
impl App {
    pub fn select_otp(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut() {
            s.selected = Some(id.to_owned());
        }
        self.sync_otp_fields(window, cx);
        cx.notify();
    }

    pub fn sync_otp_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.boxes.session.as_ref().and_then(|s| {
            let id = s.selected.as_ref()?;
            let it = s.vault.otps.iter().find(|o| &o.id == id)?;
            Some((it.name.clone(), it.secret.to_string()))
        });
        if let Some((name, secret)) = data {
            self.set_field("otp_name", &name, window, cx);
            self.set_field("otp_secret", &secret, window, cx);
        }
    }

    pub fn copy_code(&mut self, id: &str, cx: &mut Context<Self>) {
        let secret = self.boxes.session.as_ref().and_then(|s| {
            s.vault
                .otps
                .iter()
                .find(|o| o.id == id)
                .map(|o| o.secret.to_string())
        });
        let Some(secret) = secret else {
            return;
        };
        match totp::at(&secret, now_secs()) {
            Ok((code, _)) => {
                self.copy_text(code.as_str(), cx);
                self.set_status("Code copied", StatusKind::Saved);
            }
            Err(_) => self.fail("Invalid TOTP secret or URI"),
        }
        cx.notify();
    }
}
