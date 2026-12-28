use gpui::{Context, Window};
use pandora_core::vault::model::now_secs;
use pandora_core::vault::totp;

use crate::boxes::domain::Tab;
use crate::codes::domain as code;
use crate::shell::views::state::App;
impl App {
    pub fn new_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut() {
            s.show_new = true;
        }
        self.clear_code_draft(window, cx);
        cx.notify();
    }

    fn clear_code_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code_draft = Some((String::new(), String::new(), false));
        self.set_field("new_code_name", "", window, cx);
        self.set_field("new_code_secret", "", window, cx);
    }

    pub fn create_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.field_value("new_code_name", cx).trim().to_owned();
        let secret = self.field_value("new_code_secret", cx).trim().to_owned();
        if name.is_empty() || secret.is_empty() {
            self.fail("Give the code a name and a seed");
            return;
        }
        if totp::at(&secret, now_secs()).is_err() {
            self.fail("Invalid TOTP secret or URI");
            return;
        }
        let otp = code::make(&name, &secret);
        let id = otp.id.clone();
        if let Some(s) = self.boxes.session.as_mut() {
            s.vault.otps.push(otp);
            s.selected = Some(id);
            s.show_new = false;
            s.tab = Tab::Codes;
            s.mark_now();
        }
        self.clear_secret_fields(window, cx);
        self.code_draft = None;
        self.sync_otp_fields(window, cx);
        cx.notify();
    }
}
