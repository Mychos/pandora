use std::path::PathBuf;

use gpui::Context;

use crate::boxes::domain::{Screen, Session, StatusKind};
use crate::settings::domain as prefs;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::{self, Credentials};
impl App {
    fn replace_credentials(
        &mut self,
        path: &std::path::Path,
        creds: Credentials,
    ) -> Result<(), String> {
        let s = self
            .boxes
            .session
            .as_mut()
            .filter(|s| s.path == path)
            .ok_or("That box left the screen — password unchanged")?;
        if s.conflict || s.save_pending {
            return Err(
                "That box left the screen or has a disk conflict — the key is unchanged".into(),
            );
        }
        s.discard_drafts();
        s.disk
            .save(&s.path, &mut s.vault, &creds)
            .inspect_err(|error| s.conflict = error == crate::boxes::domain::disk::CONFLICT)?;
        s.creds = creds;
        s.dirty = false;
        s.immediate = false;
        s.last_edit = None;
        store::forget_stash(path);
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
            Ok(OpOutcome::Entered(path, creds, vault)) => {
                if matches!(kind, Some(OpKind::Unlock)) {
                    let key = self.unlock_key();
                    if self.prefs.opened(&key) {
                        prefs::save_async(&self.prefs);
                    }
                }
                self.recents = crate::auth::domain::remember(&path, None);
                self.enter(creds, vault, path, cx);
                if matches!(kind, Some(OpKind::Create)) {
                    self.set_status("Box created", StatusKind::Saved);
                }
            }
            Ok(OpOutcome::PasswordChanged(path, creds, _erase)) => {
                match self.replace_credentials(&path, creds) {
                    Ok(()) => self.set_status("Password updated", StatusKind::Saved),
                    Err(error) => self.fail(error),
                }
            }
            Ok(OpOutcome::KeyChanged(path, creds, enrolled)) => {
                let updated = self.replace_credentials(&path, creds).is_ok();
                if updated {
                    self.set_status(
                        if enrolled {
                            "The key is now part of this box — without it the box cannot be opened"
                        } else {
                            "This box no longer asks for a key"
                        },
                        StatusKind::Saved,
                    );
                } else {
                    self.fail(
                        "That box left the screen or has a disk conflict — the key is unchanged",
                    );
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
        self.auth.unlock_path = path.display().to_string();
        self.boxes.active = self.boxes.tabs.len();
        let key = prefs::box_key(&self.auth.unlock_path);
        let remote = self.prefs.remotes.get(&key).cloned();
        let mut session = Session::fresh(path, creds, vault);
        session.remote = remote;
        session.view = self.prefs.view;
        session.axis = self.prefs.axis;
        self.boxes.session = Some(session);
        if let Some(name) = self.boxes.session.as_ref().map(|s| s.vault.name.clone()) {
            self.pending_field = Some(("settings_box_name", name));
        }
        self.refresh_box_meta();
        self.screen = Screen::Main;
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
