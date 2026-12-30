use gpui::{Context, Window};

use crate::shell::views::state::{App, BoxReply};
impl App {
    pub fn make_recovery(&mut self, cx: &mut Context<Self>) {
        if self.recovery_busy {
            return;
        }
        let Some((path, mut creds)) = self
            .boxes
            .session
            .as_ref()
            .map(|s| (s.path.clone(), s.creds.clone()))
        else {
            return;
        };
        self.recovery_busy = true;
        let started = self.spawn_task("pandora-recovery", move || {
            let result = (|| {
                let code = pandora_core::vault::recovery::make_code();
                let box_id = pandora_core::vault::store::box_id(&path)?;
                pandora_core::vault::store::set_recovery(&mut creds, &code, &box_id)?;
                Ok((code, creds))
            })();
            BoxReply::Recovery { path, result }
        });
        if !started {
            self.recovery_busy = false;
            self.fail("Could not start making the recovery code");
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
