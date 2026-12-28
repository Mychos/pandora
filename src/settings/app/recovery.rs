use gpui::{Context, Window};

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::App;
impl App {
    pub fn make_recovery(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            return;
        };
        let code = pandora_core::vault::recovery::make_code();
        let box_id = match pandora_core::vault::store::box_id(&path) {
            Ok(id) => id,
            Err(e) => {
                self.fail(e);
                return;
            }
        };
        if let Some(s) = self.boxes.session.as_mut() {
            match pandora_core::vault::store::set_recovery(&mut s.creds, &code, &box_id) {
                Ok(()) => {
                    s.mark_dirty();
                    self.auth.code_shown = Some(code);
                    self.set_status(
                        "A recovery code was made — it is written with the next save",
                        StatusKind::Saved,
                    );
                }
                Err(e) => self.fail(e),
            }
        }
        cx.notify();
    }

    pub fn restore_trashed(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self
            .boxes
            .session
            .as_mut()
            .and_then(|s| s.vault.restore(id));
        if let Some(kind) = kind {
            if let Some(s) = self.boxes.session.as_mut() {
                s.last_delete = None;
                s.mark_now();
            }
            self.reveal_record(kind, id, window, cx);
            self.show_trash = false;
        }
        cx.notify();
    }
}
