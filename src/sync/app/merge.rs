use std::fs;
use std::path::Path;

use gpui::Context;
use pandora_core::vault::crypto::digest;
use pandora_core::vault::merge;
use pandora_core::vault::model::now_secs;

use super::*;
use crate::boxes::domain::StatusKind;
use crate::settings::domain::{self as prefs, FOLDER, Remote};
use crate::shell::views::state::{App, FetchedRemote, RemoteKind, RemoteReply};
impl App {
    pub(super) fn remember_remote(&mut self, path: &Path, remote: Remote) {
        let key = prefs::box_key(&path.display().to_string());
        self.prefs.remotes.insert(key, remote.clone());
        prefs::save_async(&self.prefs);
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
            s.remote = Some(remote.clone());
        }
        if let Some(s) = self.boxes.tabs.iter_mut().find(|s| s.path == path) {
            s.remote = Some(remote);
        }
    }

    pub(super) fn merge_remote(
        &mut self,
        fetched: FetchedRemote,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let path = fetched.path.clone();
        let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) else {
            self.set_status("That box was closed — nothing merged", StatusKind::Info);
            cx.notify();
            return None;
        };
        s.discard_drafts();
        if merge::equal(&s.vault, &fetched.vault) {
            let mut remote = s.remote.clone()?;
            match fetched.kind {
                RemoteKind::Folder => {
                    remote.stamp = fetched.stamp;
                    remote.digest = fs::read(&s.path).map(|b| digest(&b)).unwrap_or_default();
                }
                RemoteKind::Github => remote.sha = fetched.sha,
            }
            self.remember_remote(&path, remote);
            self.set_status("Already in sync", StatusKind::Info);
            cx.notify();
            return Some(false);
        }
        let folded = merge::merge(&s.vault, &fetched.vault, now_secs());
        let said = merge::summary(folded.adopted, folded.conflicts);
        s.vault = folded.vault;
        s.mark_now();
        if let Err(e) = crate::boxes::app::save_session(s) {
            self.fail(e);
            cx.notify();
            return None;
        }
        let local_digest = fs::read(&s.path).map(|b| digest(&b)).unwrap_or_default();
        let sending = !merge::equal(&s.vault, &fetched.vault);
        let mut remote = s.remote.clone()?;
        match fetched.kind {
            RemoteKind::Folder => {
                remote.stamp = fetched.stamp;
                remote.digest = local_digest;
            }
            RemoteKind::Github => remote.sha = fetched.sha,
        }
        let read_only = fetched.kind == RemoteKind::Folder && remote.read_only;
        self.remember_remote(&path, remote);
        let text = if sending {
            if said.is_empty() {
                "Merged with the remote copy".to_owned()
            } else {
                format!("{said} — sending")
            }
        } else if said.is_empty() {
            "Merged with the remote copy".to_owned()
        } else {
            said
        };
        self.set_status(text, StatusKind::Saved);
        cx.notify();
        if read_only {
            return None;
        }
        Some(sending)
    }

    pub(crate) fn apply_remote(&mut self, reply: RemoteReply, cx: &mut Context<Self>) {
        match reply {
            RemoteReply::Fetched(fetched) => {
                let fetched = *fetched;
                let path = fetched.path.clone();
                let kind = fetched.kind;
                let stamp = fetched.stamp;
                let sha = fetched.sha.clone();
                if let Some(sending) = self.merge_remote(fetched, cx)
                    && sending
                {
                    match kind {
                        RemoteKind::Folder => {
                            let guard = if stamp != 0 {
                                FolderGuard::Stamp(stamp)
                            } else {
                                FolderGuard::Unguarded
                            };
                            self.spawn_folder_write(&path, guard, cx);
                        }
                        RemoteKind::Github => self.github_push_with(Some(sha), cx),
                    }
                }
            }
            RemoteReply::Missing(path) => {
                let read_only = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.as_ref())
                    .is_some_and(|r| r.read_only);
                if read_only {
                    self.set_status(
                        "The folder is read-only — the mirror is paused",
                        StatusKind::Info,
                    );
                } else {
                    self.spawn_folder_write(&path, FolderGuard::Missing, cx);
                }
            }
            RemoteReply::Unchanged(path, stamp) => {
                if let Some(mut remote) = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.clone())
                {
                    remote.stamp = stamp;
                    self.remember_remote(&path, remote);
                    self.set_status("Already in sync", StatusKind::Info);
                }
            }
            RemoteReply::Blocked(path, why) => {
                if let Some(mut remote) = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.clone())
                    && remote.kind == FOLDER
                {
                    remote.blocked = true;
                    self.remember_remote(&path, remote);
                }
                self.fail(why);
            }
            RemoteReply::Moved(_path) => {
                self.set_status(
                    "The folder changed while writing — run sync again",
                    StatusKind::Info,
                );
            }
            RemoteReply::Written(path, stamp, local_digest) => {
                if let Some(mut remote) = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.clone())
                {
                    remote.stamp = stamp;
                    remote.digest = local_digest;
                    remote.blocked = false;
                    self.remember_remote(&path, remote);
                }
                self.set_status("Synced to the folder", StatusKind::Saved);
            }
            RemoteReply::Pushed(path, sha) => {
                if let Some(mut remote) = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.clone())
                {
                    remote.sha = sha;
                    self.remember_remote(&path, remote);
                }
                if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path)
                    && !s.dirty
                {
                    s.push_at = None;
                }
                self.set_status("Sent the box to the repo", StatusKind::Saved);
            }
            RemoteReply::Refused(path, secs) => {
                self.github_write_refused(&path, secs);
            }
            RemoteReply::Conflict(path) => {
                if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                    s.push_at = None;
                }
                self.set_status(
                    "The repo has a newer version — pulling it",
                    StatusKind::Info,
                );
                self.github_pull(cx);
            }
            RemoteReply::Erased(path) => {
                if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                    s.push_at = None;
                }
                if let Some(mut remote) = self
                    .boxes
                    .session
                    .as_ref()
                    .filter(|s| s.path == path)
                    .and_then(|s| s.remote.clone())
                {
                    remote.sha.clear();
                    self.remember_remote(&path, remote);
                }
                self.set_status(
                    "The repo no longer has this box — the next send creates it again",
                    StatusKind::Saved,
                );
            }
        }
        cx.notify();
    }
}
