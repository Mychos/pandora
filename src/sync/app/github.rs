use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use gpui::{Context, Window};

use super::*;
use crate::boxes::domain::StatusKind;
use crate::settings::domain::GITHUB;
use crate::shell::views::state::{App, GithubReply, RemoteKind, RemoteReply};
impl App {
    pub fn github_pull(&mut self, cx: &mut Context<Self>) {
        if self.github_busy {
            return;
        }
        let Some(token) = self.github_token.clone() else {
            self.fail("Sign in to GitHub first");
            return;
        };
        let Some(remote) = self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.remote.clone())
            .filter(|r| r.kind == GITHUB)
        else {
            self.fail("This box is not in a repo yet");
            return;
        };
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let path = s.path.clone();
        let creds = s.creds.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| -> Result<RemoteReply, String> {
                let blob = pandora_core::github_sync::get(&remote.repo, &remote.file, &token)?;
                fetch_github(&path, RemoteKind::Github, &blob.bytes, blob.sha, &creds)
            })();
            let _ = tx.send(result.map(GithubReply::Remote));
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        self.set_status("Getting the newer version from the repo…", StatusKind::Info);
        cx.notify();
    }

    pub fn github_push(&mut self, cx: &mut Context<Self>) {
        self.github_push_with(None, cx);
    }

    pub(super) fn github_push_with(&mut self, sha: Option<String>, cx: &mut Context<Self>) {
        if self.github_busy {
            return;
        }
        let Some(token) = self.github_token.clone() else {
            self.fail("Sign in to GitHub first");
            return;
        };
        let _ = token;
        let Some(path) = self.boxes.session.as_ref().and_then(|s| {
            s.remote
                .as_ref()
                .filter(|r| r.kind == GITHUB)
                .map(|_| s.path.clone())
        }) else {
            self.fail("This box is not in a repo yet");
            return;
        };
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        if s.dirty || s.save_pending || s.vault.seq == 0 {
            let already = s.save_pending;
            let version = s.edit_version.wrapping_add(1);
            let vault = s.snapshot();
            let creds = s.creds.clone();
            if s.conflict {
                self.fail(crate::boxes::domain::disk::CONFLICT);
                return;
            }
            let waiting =
                already || self.send_save(path.clone(), vault, creds, version, s.disk.clone());
            if waiting
                && !already
                && let Some(s) = self.boxes.session.as_mut()
            {
                s.edit_version = version;
                s.save_version = version;
                s.save_pending = true;
            }
            if waiting {
                self.pending_after_save =
                    Some((path, crate::shell::views::state::AfterSave::PushGithub(sha)));
                self.github_busy = true;
                self.set_status("Sending the box to the repo…", StatusKind::Info);
                cx.notify();
                return;
            }
        }
        self.github_push_with_now(sha, cx);
    }

    pub(crate) fn github_push_with_now(&mut self, sha: Option<String>, cx: &mut Context<Self>) {
        let Some(token) = self.github_token.clone() else {
            self.github_busy = false;
            self.fail("Sign in to GitHub first");
            return;
        };
        let Some(s) = self.boxes.session.as_ref() else {
            self.github_busy = false;
            return;
        };
        let Some(remote) = s.remote.clone().filter(|r| r.kind == GITHUB) else {
            self.github_busy = false;
            self.fail("This box is not in a repo yet");
            return;
        };
        let path = s.path.clone();
        let push_sha = sha.or_else(|| (!remote.sha.is_empty()).then(|| remote.sha.clone()));
        let (tx, rx) = mpsc::channel();
        let worker_path = path.clone();
        self.github_quota.record(Instant::now());
        std::thread::Builder::new()
            .name("pandora-github".into())
            .spawn(move || {
                let result = (|| -> Result<RemoteReply, String> {
                    let bytes = fs::read(&worker_path)
                        .map_err(|e| format!("Cannot read the box file: {e}"))?;
                    if bytes.len() > pandora_core::github_sync::MAX_FILE {
                        return Err(format!(
                            "This box is {} — a repo file holds at most {}",
                            crate::shared::ui::size_human(bytes.len()),
                            crate::shared::ui::size_human(pandora_core::github_sync::MAX_FILE)
                        ));
                    }
                    pandora_core::github_sync::put(
                        &remote.repo,
                        &remote.file,
                        &token,
                        &bytes,
                        push_sha.as_deref(),
                        pandora_core::github_sync::Fingerprint::SUBJECT,
                    )
                    .map(|written| match written {
                        pandora_core::github_sync::Written::Sha(sha) => {
                            RemoteReply::Pushed(worker_path.clone(), sha)
                        }
                        pandora_core::github_sync::Written::Conflict => {
                            RemoteReply::Conflict(worker_path.clone())
                        }
                        pandora_core::github_sync::Written::Later(secs) => {
                            RemoteReply::Refused(worker_path.clone(), secs)
                        }
                    })
                })();
                let _ = tx.send(result.map(GithubReply::Remote));
            })
            .ok();
        self.github_rx = Some(rx);
        self.github_busy = true;
        self.set_status("Sending the box to the repo…", StatusKind::Info);
        cx.notify();
    }

    pub fn github_erase(&mut self, cx: &mut Context<Self>) {
        if self.github_busy {
            return;
        }
        let Some(token) = self.github_token.clone() else {
            self.fail("Sign in to GitHub first");
            return;
        };
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(remote) = s.remote.clone().filter(|r| r.kind == GITHUB) else {
            self.fail("This box is not in a repo yet");
            return;
        };
        if remote.sha.is_empty() {
            self.fail("There is no repo copy to remove");
            return;
        }
        let path = s.path.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result =
                pandora_core::github_sync::erase(&remote.repo, &remote.file, &remote.sha, &token)
                    .map(|()| RemoteReply::Erased(path.clone()));
            let _ = tx.send(result.map(GithubReply::Remote));
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        self.set_status("Removing the repo's copy…", StatusKind::Info);
        cx.notify();
    }

    pub fn github_login(&mut self, cx: &mut Context<Self>) {
        if self.github_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || match pandora_core::github_sync::start() {
            Ok(device) => {
                let code = device.code().to_owned();
                let verify = device.verify.clone();
                let open = device.open.clone();
                if tx.send(Ok(GithubReply::Code(code, verify, open))).is_err() {
                    return;
                }
                match pandora_core::github_sync::await_token(device) {
                    Ok(session) => {
                        let _ = tx.send(Ok(GithubReply::Token(session)));
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        cx.notify();
    }

    pub fn github_sign_out(&mut self, cx: &mut Context<Self>) {
        self.clear_github();
        self.forget_github();
        self.set_status("Signed out of GitHub", StatusKind::Info);
        cx.notify();
    }

    pub fn fetch_repos(&mut self, cx: &mut Context<Self>) {
        let Some(token) = self.github_token.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = pandora_core::github_sync::repos(&token)
                .map(|(repos, _)| GithubReply::Repos(repos));
            let _ = tx.send(result);
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        cx.notify();
    }

    pub fn github_list(&mut self, repo: &str, cx: &mut Context<Self>) {
        let Some(token) = self.github_token.clone() else {
            return;
        };
        let repo_owned = repo.to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result =
                pandora_core::github_sync::list(&repo_owned, &token).map(GithubReply::Boxes);
            let _ = tx.send(result);
        });
        self.github_repo = Some(repo.to_owned());
        self.github_boxes.clear();
        self.github_rx = Some(rx);
        self.github_busy = true;
        cx.notify();
    }

    pub fn github_open(
        &mut self,
        repo: &str,
        file: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(token) = self.github_token.clone() else {
            return;
        };
        let repo_owned = repo.to_owned();
        let file_owned = file.to_owned();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| -> Result<(PathBuf, String, String), String> {
                let blob = pandora_core::github_sync::get(&repo_owned, &file_owned, &token)?;
                let dir = pandora_core::vault::store::source_dir(GITHUB, &repo_owned);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = dir.join(&file_owned);
                pandora_core::vault::store::write_private(&path, &blob.bytes)?;
                let key = crate::settings::domain::box_key(&path.display().to_string());
                Ok((path, blob.sha, key))
            })();
            let _ = tx.send(result.map(|(path, sha, key)| {
                GithubReply::Opened(path, repo_owned, file_owned, sha, key)
            }));
        });
        self.github_rx = Some(rx);
        self.github_busy = true;
        cx.notify();
    }
}
