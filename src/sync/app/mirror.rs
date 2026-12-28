pub(super) use pandora_core::folder::Guard as FolderGuard;
use pandora_core::folder::{Folder, NAME as FOLDER_FILE, Write};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::crypto::digest;

use super::*;
use crate::boxes::domain::StatusKind;
use crate::settings::domain::{self as prefs, FOLDER, Remote};
use crate::shell::views::state::{App, FetchedRemote, GithubReply, Pick, RemoteKind, RemoteReply};
fn folder(dir: &Path) -> impl Folder {
    #[cfg(target_os = "android")]
    {
        pandora_core::folder::saf::Safe::new(dir.to_string_lossy())
    }
    #[cfg(not(target_os = "android"))]
    {
        pandora_core::folder::local::Local::new(dir)
    }
}

enum FolderWrite {
    Filed(u64),
    Moved,
}

fn write_folder(dir: &Path, bytes: &[u8], guard: FolderGuard) -> Result<FolderWrite, String> {
    let store = folder(dir);
    match store.write(FOLDER_FILE, bytes, guard)? {
        Write::Filed => Ok(FolderWrite::Filed(store.stamp(FOLDER_FILE)?.unwrap_or(0))),
        Write::Moved => Ok(FolderWrite::Moved),
    }
}

impl App {
    pub fn pick_folder_mirror(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .pick_folder()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::FolderMirror, rx));
        cx.notify();
    }

    pub fn set_mirror_folder(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let path = s.path.clone();
        let key = prefs::box_key(&path.display().to_string());
        let remote = Remote {
            kind: FOLDER.to_owned(),
            repo: String::new(),
            file: "vault.pandora".to_owned(),
            sha: String::new(),
            folder: folder.display().to_string(),
            digest: String::new(),
            stamp: 0,
            read_only: false,
            blocked: false,
        };
        self.prefs.remotes.insert(key, remote.clone());
        prefs::save_async(&self.prefs);
        s.remote = Some(remote);
        self.sync_folder(cx);
    }

    pub fn forget_mirror(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let key = prefs::box_key(&s.path.display().to_string());
        self.prefs.remotes.remove(&key);
        prefs::save_async(&self.prefs);
        s.remote = None;
        cx.notify();
    }

    pub fn sync_folder(&mut self, cx: &mut Context<Self>) {
        if self.github_busy {
            return;
        }
        let Some(remote) = self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.remote.clone())
            .filter(|r| r.kind == FOLDER)
        else {
            self.fail("This box is not mirrored to a folder");
            return;
        };
        if remote.folder.is_empty() {
            self.fail("This box is not mirrored to a folder");
            return;
        }
        let Some((path, dirty, pending)) = self
            .boxes
            .session
            .as_ref()
            .map(|s| (s.path.clone(), s.dirty || s.vault.seq == 0, s.save_pending))
        else {
            return;
        };
        if dirty || pending {
            if !pending {
                self.save_all_async(cx);
            }
            self.pending_after_save =
                Some((path, crate::shell::views::state::AfterSave::SyncFolder));
            self.github_busy = true;
            self.set_status("Syncing with the folder…", StatusKind::Info);
            cx.notify();
            return;
        }
        self.save_all_async(cx);
        self.start_sync_folder(remote, cx);
    }

    pub(crate) fn start_sync_folder(&mut self, remote: Remote, cx: &mut Context<Self>) {
        let Some(s) = self.boxes.session.as_ref() else {
            self.github_busy = false;
            return;
        };
        let path = s.path.clone();
        let creds = s.creds.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-folder".into())
            .spawn(move || {
                let result = (|| -> Result<RemoteReply, String> {
                    let dir = PathBuf::from(&remote.folder);
                    let store = folder(&dir);
                    let stamp = store.stamp(FOLDER_FILE)?;
                    if let Some(stamp) = stamp
                        && remote.stamp != 0
                        && stamp == remote.stamp
                    {
                        if remote.blocked || remote.read_only {
                            return Ok(RemoteReply::Unchanged(path.clone(), stamp));
                        }
                        let local = fs::read(&path)
                            .map_err(|e| format!("Cannot read the box file: {e}"))?;
                        let local_digest = digest(&local);
                        if local_digest == remote.digest {
                            return Ok(RemoteReply::Unchanged(path.clone(), stamp));
                        }
                        return write_folder(&dir, &local, FolderGuard::Stamp(stamp)).map(
                            |written| match written {
                                FolderWrite::Filed(stamp) => {
                                    RemoteReply::Written(path.clone(), stamp, local_digest)
                                }
                                FolderWrite::Moved => RemoteReply::Moved(path.clone()),
                            },
                        );
                    }
                    let Some(bytes) = store.read(FOLDER_FILE)? else {
                        return Ok(RemoteReply::Missing(path.clone()));
                    };
                    match open_remote(&path, &bytes, &creds) {
                        Ok(vault) => Ok(RemoteReply::Fetched(Box::new(FetchedRemote {
                            path: path.clone(),
                            kind: RemoteKind::Folder,
                            vault,
                            stamp: stamp.unwrap_or(0),
                            sha: String::new(),
                        }))),
                        Err(e) => Ok(RemoteReply::Blocked(
                            path.clone(),
                            format!("The folder copy does not open with this box's key: {e}"),
                        )),
                    }
                })();
                let _ = tx.send(result.map(GithubReply::Remote));
            })
            .ok();
        self.github_rx = Some(rx);
        self.github_busy = true;
        self.set_status("Syncing with the folder…", StatusKind::Info);
        cx.notify();
    }

    pub(super) fn spawn_folder_write(
        &mut self,
        path: &Path,
        guard: FolderGuard,
        cx: &mut Context<Self>,
    ) {
        if self.github_busy {
            return;
        }
        let Some(remote) = self
            .boxes
            .session
            .as_ref()
            .filter(|s| s.path == path)
            .and_then(|s| s.remote.clone())
            .filter(|r| r.kind == FOLDER)
        else {
            return;
        };
        let dir = PathBuf::from(&remote.folder);
        let path = path.to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = fs::read(&path)
                .map_err(|e| format!("Cannot read the box file: {e}"))
                .and_then(|bytes| {
                    let local_digest = digest(&bytes);
                    write_folder(&dir, &bytes, guard).map(|written| match written {
                        FolderWrite::Filed(stamp) => {
                            RemoteReply::Written(path.clone(), stamp, local_digest)
                        }
                        FolderWrite::Moved => RemoteReply::Moved(path.clone()),
                    })
                });
            let _ = tx.send(result.map(GithubReply::Remote));
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        self.set_status("Filing the box in the folder…", StatusKind::Info);
        cx.notify();
    }
}
