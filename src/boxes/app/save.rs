use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::Context;

use crate::boxes::domain::Session;
use crate::boxes::domain::disk::{CONFLICT, Disk};
use crate::settings::domain as prefs;
use crate::shell::views::state::{
    AfterSave, App, ExitAction, PendingExit, SaveCommand, SaveJob, SaveResult,
};
use pandora_core::shared::i18n::tf;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::Credentials;
use std::sync::mpsc;
fn send_job(
    tx: &mpsc::Sender<SaveCommand>,
    pending: &mut usize,
    path: PathBuf,
    vault: Vault,
    creds: Credentials,
    version: u64,
    disk: Disk,
) -> bool {
    let job = SaveJob {
        disk,
        path,
        vault: Box::new(vault),
        creds,
        version,
    };
    if tx.send(SaveCommand::Save(job)).is_ok() {
        *pending = pending.saturating_add(1);
        true
    } else {
        false
    }
}

fn queue_one(tx: &mpsc::Sender<SaveCommand>, pending: &mut usize, session: &mut Session) -> bool {
    if session.conflict || (!session.dirty && session.vault.seq > 0) {
        return false;
    }
    if session.save_pending {
        return true;
    }
    let version = session.edit_version.wrapping_add(1);
    if send_job(
        tx,
        pending,
        session.path.clone(),
        session.snapshot(),
        session.creds.clone(),
        version,
        session.disk.clone(),
    ) {
        session.edit_version = version;
        session.save_version = version;
        session.save_pending = true;
        true
    } else {
        session.save_failed = true;
        false
    }
}

impl App {
    pub(crate) fn send_save(
        &mut self,
        path: PathBuf,
        vault: Vault,
        creds: Credentials,
        version: u64,
        disk: Disk,
    ) -> bool {
        send_job(
            &self.save_tx,
            &mut self.pending_saves,
            path,
            vault,
            creds,
            version,
            disk,
        )
    }

    pub fn schedule_save(&mut self, cx: &mut Context<Self>) {
        let App {
            boxes,
            save_tx,
            pending_saves,
            ..
        } = self;
        let Some(s) = boxes.session.as_mut() else {
            return;
        };
        if s.save_pending || s.conflict || !s.dirty {
            return;
        }
        queue_one(save_tx, pending_saves, s);
        cx.notify();
    }

    pub fn save_all_async(&mut self, cx: &mut Context<Self>) {
        let App {
            boxes,
            save_tx,
            pending_saves,
            ..
        } = self;
        let mut queued = false;
        if let Some(s) = boxes.session.as_mut() {
            queued |= queue_one(save_tx, pending_saves, s);
        }
        for s in boxes.tabs.iter_mut() {
            queued |= queue_one(save_tx, pending_saves, s);
        }
        if queued {
            cx.notify();
        }
    }

    pub(super) fn poll_saves(&mut self, cx: &mut Context<Self>) -> bool {
        let mut any = false;
        loop {
            match self.save_rx.try_recv() {
                Ok(result) => {
                    self.apply_save(result, cx);
                    any = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pending_saves = 0;
                    break;
                }
            }
        }
        any
    }

    pub(super) fn apply_save(&mut self, result: SaveResult, cx: &mut Context<Self>) {
        self.pending_saves = self.pending_saves.saturating_sub(1);
        let SaveResult {
            path,
            version,
            result: saved,
            size,
            backup,
        } = result;
        if self.boxes.session.as_ref().is_some_and(|s| s.path == path) {
            self.box_meta = Some(crate::shell::views::state::BoxMeta {
                path: path.clone(),
                size,
                backup,
            });
        }
        let saved_ok = saved.is_ok();
        let saved_error = saved.as_ref().err().cloned();
        let mut failure = None;
        let mut matched = false;
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
            matched = true;
            s.save_pending = false;
            s.save_failed = saved.is_err();
            match &saved {
                Ok(vault) => {
                    if s.edit_version == version {
                        s.dirty = false;
                        s.immediate = false;
                        s.last_edit = None;
                    }
                    s.vault.reconcile(vault);
                    s.conflict = false;
                    if s.remote
                        .as_ref()
                        .is_some_and(|r| r.kind == prefs::FOLDER && !r.read_only && !r.blocked)
                    {
                        self.folder_next = Some(Instant::now() + Duration::from_millis(750));
                    }
                }
                Err(error) => {
                    s.conflict = error == CONFLICT;
                    s.immediate = false;
                    s.last_edit = Some(Instant::now());
                    failure = Some(error.clone());
                    if self
                        .pending_after_save
                        .as_ref()
                        .is_some_and(|(pending, _)| pending == &path)
                    {
                        self.pending_after_save = None;
                        self.github_busy = false;
                    }
                }
            }
        }
        if !matched && let Some(s) = self.boxes.tabs.iter_mut().find(|s| s.path == path) {
            s.save_pending = false;
            s.save_failed = saved.is_err();
            if let Ok(vault) = &saved {
                s.vault.reconcile(vault);
                if s.edit_version == version {
                    s.dirty = false;
                }
            } else if let Err(error) = &saved {
                s.conflict = error == CONFLICT;
                failure = Some(error.clone());
            }
        }
        let cred_changed = self
            .pending_creds
            .as_ref()
            .is_some_and(|(pending, _, _)| pending == &path);
        if cred_changed {
            let (_, creds, message) = self.pending_creds.take().unwrap();
            self.op_kind = None;
            if saved_ok {
                if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                    s.creds = creds;
                    pandora_core::vault::store::forget_stash(&path);
                    self.set_status(message, crate::boxes::domain::StatusKind::Saved);
                } else {
                    self.fail("That box left the screen — nothing changed");
                }
            }
        }
        if let Some(error) = failure {
            self.fail(tf("save failed: {error}", &[("error", &error)]));
        } else if cred_changed && !saved_ok {
            self.fail(tf(
                "save failed: {error}",
                &[("error", &saved_error.as_deref().unwrap_or(""))],
            ));
        }
        let mut waiting = Vec::new();
        for pending in std::mem::take(&mut self.bridge_saves) {
            if pending.path != path {
                waiting.push(pending);
                continue;
            }
            if saved_ok {
                if version >= pending.required {
                    crate::bridge::domain::Bridge::reply(
                        pending.stream,
                        pending.id,
                        &pending.response,
                    );
                    self.last_activity = Instant::now();
                    if matches!(
                        pending.response,
                        pandora_core::bridge::protocol::Response::Saved { .. }
                    ) {
                        self.set_status(
                            "Saved from the browser",
                            crate::boxes::domain::StatusKind::Saved,
                        );
                    }
                } else {
                    waiting.push(pending);
                }
            } else {
                crate::bridge::domain::Bridge::reply(
                    pending.stream,
                    pending.id,
                    &pandora_core::bridge::protocol::Response::Error {
                        message: saved_error
                            .clone()
                            .unwrap_or_else(|| "Saving failed".to_owned()),
                    },
                );
            }
        }
        self.bridge_saves = waiting;
        cx.notify();
    }

    pub fn request_exit(&mut self, action: ExitAction, cx: &mut Context<Self>) {
        if self.pending_exit.is_some() || self.exit_ready.is_some() {
            return;
        }
        self.save_all_async(cx);
        let still_saving = self.pending_saves > 0
            || self
                .boxes
                .session
                .as_ref()
                .is_some_and(|s| s.save_pending)
            || self.boxes.tabs.iter().any(|s| s.save_pending);
        if still_saving {
            self.pending_exit = Some(PendingExit {
                action,
                deadline: Instant::now() + Duration::from_secs(5),
            });
        } else {
            self.finish_exit(action, cx);
        }
        cx.notify();
    }

    fn finish_exit(&mut self, action: ExitAction, cx: &mut Context<Self>) {
        match action {
            ExitAction::InstallUpdate => self.complete_install(cx),
            ExitAction::CloseWindow | ExitAction::RestartUpdate => {
                self.exit_ready = Some(action)
            }
        }
    }

    pub(super) fn poll_exit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pending) = self.pending_exit else {
            return false;
        };
        if self.pending_saves > 0 && Instant::now() < pending.deadline {
            return false;
        }
        self.pending_exit = None;
        self.finish_exit(pending.action, cx);
        true
    }

    pub fn resume_after_save(&mut self, cx: &mut Context<Self>) {
        let Some((path, action)) = self.pending_after_save.clone() else {
            return;
        };
        let state = self
            .boxes
            .session
            .as_ref()
            .filter(|s| s.path == path)
            .map(|s| (s.dirty, s.save_pending));
        match state {
            None => {
                self.pending_after_save = None;
                self.github_busy = false;
            }
            Some((_, true)) => {}
            Some((true, false)) => {
                self.save_all_async(cx);
                if !self.boxes.session.as_ref().is_some_and(|s| s.save_pending) {
                    self.pending_after_save = None;
                    self.github_busy = false;
                    self.fail(tf(
                        "save failed: {error}",
                        &[("error", &"Saving is unavailable".to_owned())],
                    ));
                }
            }
            Some((false, false)) => {
                self.pending_after_save = None;
                match action {
                    AfterSave::SyncFolder => {
                        if let Some(remote) = self
                            .boxes
                            .session
                            .as_ref()
                            .and_then(|s| s.remote.clone())
                            .filter(|r| r.kind == prefs::FOLDER)
                        {
                            self.start_sync_folder(remote, cx);
                        } else {
                            self.github_busy = false;
                            self.fail("This box is not mirrored to a folder");
                        }
                    }
                    AfterSave::PushGithub(sha) => self.github_push_with_now(sha, cx),
                }
            }
        }
    }

    pub(super) fn queue_closed(&mut self, mut session: Session) {
        session.discard_drafts();
        if session.conflict || (!session.dirty && session.vault.seq > 0) {
            return;
        }
        self.send_save(
            session.path,
            session.vault,
            session.creds,
            session.save_version,
            session.disk,
        );
    }
}
