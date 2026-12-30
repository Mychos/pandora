use std::path::PathBuf;

use gpui::Context;

use crate::boxes::domain::{Screen, Session, StatusKind};
use crate::settings::domain as prefs;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::Credentials;
impl App {
    fn queue_credentials(
        &mut self,
        path: std::path::PathBuf,
        creds: Credentials,
        message: String,
    ) -> Result<(), String> {
        let (version, vault, disk) = {
            let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) else {
                return Err("That box left the screen — nothing changed".to_owned());
            };
            if s.conflict || s.save_pending {
                return Err(
                    "That box left the screen or has a disk conflict — nothing changed".into(),
                );
            }
            s.discard_drafts();
            (s.edit_version, s.snapshot(), s.disk.clone())
        };
        if !self.send_save(path.clone(), vault, creds.clone(), version, disk) {
            if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                s.save_failed = true;
            }
            return Err("Saving is unavailable".to_owned());
        }
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
            s.save_pending = true;
            s.save_version = version;
            s.save_failed = false;
        }
        self.pending_creds = Some((path, creds, message));
        Ok(())
    }

    pub fn spawn_op(
        &mut self,
        kind: OpKind,
        job: impl FnOnce() -> Result<OpOutcome, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.op_kind.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-auth".into())
            .spawn(move || {
                let _ = tx.send(job());
            })
            .ok();
        self.op_kind = Some(kind);
        self.op_rx = Some(rx);
        cx.notify();
    }

    pub(super) fn poll_op(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.op_rx.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("Operation interrupted".to_owned())
            }
        };
        let kind = self.op_kind.take();
        self.op_rx = None;
        self.pending_clear_secrets = true;
        match result {
            Ok(OpOutcome::Entered(path, creds, vault, key)) => {
                if matches!(kind, Some(OpKind::Unlock)) && self.prefs.opened(&key) {
                    prefs::save_async(&self.prefs);
                }
                let _ = self
                    .recents_tx
                    .send(crate::shell::views::state::RecentsJob::Remember(
                        path.clone(),
                    ));
                self.enter_with_key(creds, vault, path, key, cx);
                if matches!(kind, Some(OpKind::Create)) {
                    self.set_status("Box created", StatusKind::Saved);
                }
            }
            Ok(OpOutcome::PasswordChanged(path, creds, _erase)) => {
                match self.queue_credentials(path, creds, t("Password updated").to_owned()) {
                    Ok(()) => self.op_kind = Some(OpKind::ChangePassword),
                    Err(error) => self.fail(error),
                }
            }
            Ok(OpOutcome::KeyChanged(path, creds, enrolled)) => {
                let message = if enrolled {
                    "The key is now part of this box — without it the box cannot be opened"
                } else {
                    "This box no longer asks for a key"
                };
                match self.queue_credentials(path, creds, message.to_owned()) {
                    Ok(()) => self.op_kind = Some(OpKind::EnrolKey),
                    Err(error) => self.fail(error),
                }
            }
            Ok(OpOutcome::AccessAdded(path, creds, slot_id, name)) => {
                let still_open =
                    if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                        s.vault.name_access(&slot_id, &name);
                        true
                    } else {
                        false
                    };
                if !still_open {
                    self.fail("That box left the screen — nothing changed");
                } else {
                    match self.queue_credentials(path, creds, t("New password added").to_owned()) {
                        Ok(()) => self.op_kind = Some(OpKind::AddAccess),
                        Err(error) => self.fail(error),
                    }
                }
            }
            Ok(OpOutcome::AccessRevoked(path, creds, slot_id)) => {
                let still_open =
                    if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                        s.vault.forget_access(&slot_id);
                        true
                    } else {
                        false
                    };
                if !still_open {
                    self.fail("That box left the screen — nothing changed");
                } else {
                    match self.queue_credentials(
                        path,
                        creds,
                        t("Password removed — the box was re-encrypted").to_owned(),
                    ) {
                        Ok(()) => self.op_kind = Some(OpKind::RevokeAccess),
                        Err(error) => self.fail(error),
                    }
                }
            }
            Err(error) => self.fail(error),
        }
        true
    }

    pub fn enter(
        &mut self,
        creds: Credentials,
        vault: Vault,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let key = prefs::box_key_local(&path.display().to_string());
        self.enter_with_key(creds, vault, path, key, cx);
    }

    pub(crate) fn enter_with_key(
        &mut self,
        creds: Credentials,
        vault: Vault,
        path: PathBuf,
        key: String,
        cx: &mut Context<Self>,
    ) {
        if self.boxes.session.as_ref().is_some_and(|s| s.path == path)
            || self.boxes.tabs.iter().any(|s| s.path == path)
        {
            self.fail("That box is already open");
            return;
        }
        self.save_all_async(cx);
        self.reset_all_custom_fields();
        if let Some(current) = self.boxes.session.as_mut() {
            current.discard_drafts();
        }
        if let Some(current) = self.boxes.session.take() {
            let index = self.boxes.active.min(self.boxes.tabs.len());
            self.boxes.tabs.insert(index, current);
        }
        let path_text = path.display().to_string();
        self.auth.unlock_path = path_text.clone();
        self.unlock_key = Some((path_text, key.clone()));
        self.unlock_key_rx = None;
        self.unlock_after_key = None;
        self.boxes.active = self.boxes.tabs.len();
        let remote = self.prefs.remotes.get(&key).cloned();
        let mut session = Session::fresh(path, creds, vault);
        session.key = key;
        session.remote = remote;
        session.view = self.prefs.view;
        session.axis = self.prefs.axis;
        self.boxes.session = Some(session);
        if let Some(name) = self.boxes.session.as_ref().map(|s| s.vault.name.clone()) {
            self.pending_field = Some(("settings_box_name", name));
        }
        self.refresh_box_meta();
        self.screen = Screen::Main;
        self.note_rx = None;
        self.note_error = None;
        self.pending_note_sync = false;
        self.drive_search_rx = None;
        self.kinds_rx = None;
        self.audio_loading = None;
        self.audio_rx = None;
        self.preview_rx = None;
        self.health_rx = None;
        self.find = Default::default();
        self.find_notes = Default::default();
        self.confirm = None;
        cx.notify();
        if self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.remote.as_ref())
            .is_some_and(|r| r.kind == prefs::FOLDER)
        {
            self.sync_folder(cx);
        }
    }
}
