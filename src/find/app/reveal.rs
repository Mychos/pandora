use gpui::{Context, Window};
use pandora_core::vault::model::Kind;

use crate::boxes::domain::Tab;
use crate::shell::views::state::App;
impl App {
    pub fn reveal_record(
        &mut self,
        kind: Kind,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.vault.any(id))
            .and_then(|it| it.folder().map(str::to_owned));
        self.empty_record_draft(window, cx);
        if let Some(s) = self.boxes.session.as_mut() {
            s.discard_drafts();
            s.tab = Tab::of(kind);
            s.selected = Some(id.to_owned());
            s.search.clear();
            s.editing_entry = None;
            s.editing_folder = None;
            if kind != Kind::Login {
                s.folder = folder;
            }
        }
        match kind {
            Kind::Login => self.sync_login_fields(window, cx),
            Kind::Otp => self.sync_otp_fields(window, cx),
            Kind::Note | Kind::File => {
                let result = if let Some(s) = self.boxes.session.as_mut() {
                    let result = s.vault.ensure_note(id);
                    s.editing_entry = Some(id.to_owned());
                    result
                } else {
                    Ok(())
                };
                if let Err(e) = result {
                    self.fail(e);
                }
                self.sync_drive_fields(window, cx);
            }
            Kind::Passkey => {}
        }
        cx.notify();
    }

    pub(super) fn empty_record_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_field("entry_name", "", window, cx);
        self.set_field("entry_username", "", window, cx);
        self.set_field("entry_url", "", window, cx);
        self.set_field("entry_password", "", window, cx);
        self.set_area("entry_notes", "", window, cx);
    }
}
