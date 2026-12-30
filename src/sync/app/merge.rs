use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use gpui::Context;
use pandora_core::shared::i18n::t;
use pandora_core::vault::crypto::digest;
use pandora_core::vault::merge;
use pandora_core::vault::model::now_secs;

use super::*;
use crate::boxes::domain::StatusKind;
use crate::settings::domain::{self as prefs, FOLDER, Remote};
use crate::shell::views::state::{
    App, BoxReply, FetchedRemote, MergeDone, RemoteKind, RemoteReply,
};
impl App {
    pub(super) fn remember_remote(&mut self, path: &Path, remote: Remote) {
        let Some(key) = self
            .boxes
            .session
            .iter()
            .chain(self.boxes.tabs.iter())
            .find(|s| s.path == path)
            .map(|s| s.key.clone())
        else {
            return;
        };
        self.prefs.remotes.insert(key, remote.clone());
        prefs::save_async(&self.prefs);
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
            s.remote = Some(remote.clone());
        }
        if let Some(s) = self.boxes.tabs.iter_mut().find(|s| s.path == path) {
            s.remote = Some(remote);
        }
    }

    pub(super) fn spawn_merge_remote(&mut self, fetched: FetchedRemote, cx: &mut Context<Self>) {
        let path = fetched.path.clone();
        let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) else {
            self.github_busy = false;
            self.set_status("That box was closed — nothing merged", StatusKind::Info);
            cx.notify();
            return;
        };
        s.discard_drafts();
        let Some(remote) = s.remote.clone() else {
            self.github_busy = false;
            return;
        };
        let edit_version = s.edit_version;
        let local = s.snapshot();
        let creds = s.creds.clone();
        let disk = s.disk.clone();
        let kind = fetched.kind;
        let stamp = fetched.stamp;
        let sha = fetched.sha;
        let other = fetched.vault;
        self.github_busy = true;
        self.set_status(t("Merging with the remote copy…"), StatusKind::Info);
        let started = self.spawn_task("pandora-merge", move || {
            let result = (|| -> Result<MergeDone, String> {
                let mut remote = remote;
                if merge::equal(&local, &other) {
                    match kind {
                        RemoteKind::Folder => {
                            remote.stamp = stamp;
                            remote.digest = fs::read(&path)
                                .map(|bytes| digest(&bytes))
                                .unwrap_or_default();
                        }
                        RemoteKind::Github => remote.sha = sha.clone(),
                    }
                    let read_only = kind == RemoteKind::Folder && remote.read_only;
                    return Ok(MergeDone {
                        path,
                        edit_version,
                        kind,
                        stamp,
                        sha,
                        vault: None,
                        remote,
                        message: t("Already in sync").to_owned(),
                        sending: false,
                        already: true,
                        read_only,
                    });
                }
                let folded = merge::merge(&local, &other, now_secs());
                let said = merge::summary(folded.adopted, folded.conflicts);
                let mut vault = folded.vault;
                disk.save(&path, &mut vault, &creds)?;
                let local_digest = fs::read(&path)
                    .map(|bytes| digest(&bytes))
                    .unwrap_or_default();
                let sending = !merge::equal(&vault, &other);
                match kind {
                    RemoteKind::Folder => {
                        remote.stamp = stamp;
                        remote.digest = local_digest;
                    }
                    RemoteKind::Github => remote.sha = sha.clone(),
                }
                let read_only = kind == RemoteKind::Folder && remote.read_only;
                let message = if sending {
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
                Ok(MergeDone {
                    path,
                    edit_version,
                    kind,
                    stamp,
                    sha,
                    vault: Some(vault),
                    remote,
                    message,
                    sending,
                    already: false,
                    read_only,
                })
            })();
            BoxReply::Merged { result }
        });
        if !started {
            self.github_busy = false;
            self.fail("Could not start the merge");
        }
        cx.notify();
    }

    pub(crate) fn apply_merged(
        &mut self,
        result: Result<MergeDone, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Err(error) => {
                self.github_busy = false;
                self.fail(error);
            }
            Ok(done) => {
                let Some(s) = self.boxes.session.as_ref().filter(|s| s.path == done.path) else {
                    self.github_busy = false;
                    self.set_status("That box was closed — nothing merged", StatusKind::Info);
                    cx.notify();
                    return;
                };
                if !done.already && s.edit_version != done.edit_version {
                    let other = done.vault.unwrap_or_else(|| s.vault.clone());
                    let fetched = FetchedRemote {
                        path: done.path,
                        kind: done.kind,
                        vault: other,
                        stamp: done.stamp,
                        sha: done.sha,
                    };
                    self.spawn_merge_remote(fetched, cx);
                    return;
                }
                let path = done.path;
                let kind = done.kind;
                let stamp = done.stamp;
                let sha = done.sha;
                let sending = done.sending;
                let already = done.already;
                let read_only = done.read_only;
                let message = done.message;
                if let Some(vault) = done.vault
                    && let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path)
                {
                    s.vault = vault;
                    s.dirty = false;
                    s.immediate = false;
                    s.last_edit = None;
                    s.conflict = false;
                    s.edit_version = s.edit_version.wrapping_add(1);
                    s.push_at = Some(Instant::now() + Duration::from_secs(2));
                }
                self.remember_remote(&path, done.remote);
                if already {
                    self.set_status(message, StatusKind::Info);
                } else {
                    self.set_status(message, StatusKind::Saved);
                }
                self.github_busy = false;
                cx.notify();
                if read_only {
                    return;
                }
                if sending && !already {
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
        }
    }

    pub(crate) fn apply_remote(&mut self, reply: RemoteReply, cx: &mut Context<Self>) {
        match reply {
            RemoteReply::Fetched(fetched) => {
                self.spawn_merge_remote(*fetched, cx);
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
