use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::Context;

use crate::boxes::domain::{Screen, StatusKind, Tab};
use crate::settings::domain as prefs;
use crate::shell::views::state::{App, GithubReply, Pick};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::model::now_secs;
pub(super) const AUTOSAVE: Duration = Duration::from_secs(1);

impl App {
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let mut notify = false;
        if let Some(session) = self.boxes.session.as_mut() {
            let before = session.drafts.len();
            session.prune_drafts();
            notify = session.drafts.len() != before;
        }
        #[cfg(target_os = "android")]
        {
            use pandora_core::shared::{android, autofill};
            if android::take_system_lock() {
                self.lock(cx);
            }
            if android::take_paused() {
                self.save_all_async(cx);
            }
            let session = self.boxes.session.as_mut().filter(|_| self.prefs.autofill);
            autofill::follow(session.as_ref().map(|s| (s.path.as_path(), &s.vault)));
            if let Some(s) = session {
                for login in autofill::take() {
                    if !autofill::duplicate(&s.vault, &login) {
                        pandora_core::bridge::serve::create_login(
                            &mut s.vault,
                            login.name,
                            login.username,
                            login.password.as_str(),
                            login.url,
                        );
                        s.mark_dirty();
                        notify = true;
                    }
                }
            }
        }
        if self.poll_op(cx) {
            notify = true;
        }
        if self.pump_update() {
            notify = true;
        }
        if self.poll_pick(cx) {
            notify = true;
        }
        if self.poll_github(cx) {
            notify = true;
        }
        if self.poll_github_keyring() {
            notify = true;
        }
        if self.renew_github() {
            notify = true;
        }
        self.github_auto_push(cx);
        if self.poll_bridge(cx) {
            notify = true;
        }
        if self.poll_ssh(cx) {
            notify = true;
        }
        if self.poll_qr(cx) {
            notify = true;
        }
        if self.poll_autotype(cx) {
            notify = true;
        }
        if let Some(rx) = self.preview_rx.as_ref()
            && let Ok((id, cached)) = rx.try_recv()
        {
            self.previews.insert(id, cached);
            self.preview_rx = None;
            notify = true;
        }
        if self.poll_saves(cx) {
            notify = true;
        }
        self.resume_after_save(cx);
        self.poll_tasks(cx);
        if self.poll_yubikey(cx) {
            notify = true;
        }
        if self.poll_breach() {
            notify = true;
        }
        self.sweep_clip(cx);
        if self
            .copied
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() >= Duration::from_secs(2))
        {
            self.copied = None;
            notify = true;
        }
        let wanted = self
            .prefs
            .ssh_agent
            .then(|| pandora_core::agent_core::socket_path(&self.prefs.ssh_socket));
        let App { agent, boxes, .. } = self;
        agent.poll(wanted.as_deref(), boxes.session.as_ref().map(|s| &s.vault));
        let mirror_due = self
            .boxes
            .session
            .as_ref()
            .and_then(|s| s.remote.as_ref())
            .is_some_and(|r| {
                r.kind == prefs::FOLDER && !r.read_only && !r.blocked && !self.github_busy
            });
        if mirror_due {
            let now = Instant::now();
            let due = match self.folder_next {
                Some(at) => now >= at,
                None => {
                    self.folder_next = Some(now + Duration::from_secs(15));
                    false
                }
            };
            if due {
                self.folder_next = Some(now + Duration::from_secs(15));
                self.sync_folder(cx);
            }
        } else {
            self.folder_next = None;
        }
        let autosave = self.boxes.session.as_ref().is_some_and(|s| {
            s.dirty
                && !s.save_pending
                && !s.conflict
                && (s.immediate || s.last_edit.is_none_or(|at| at.elapsed() >= AUTOSAVE))
        });
        if autosave {
            self.schedule_save(cx);
        }
        if self
            .status
            .as_ref()
            .is_some_and(|s| s.at.elapsed() > Duration::from_secs(5))
        {
            self.status = None;
            notify = true;
        }
        if self.boxes.session.is_some()
            && self.prefs.lock_after > 0
            && self.last_activity.elapsed() >= Duration::from_secs(self.prefs.lock_after)
        {
            self.lock(cx);
            self.set_status("Box locked: inactivity", StatusKind::Info);
            notify = true;
        }
        let second = now_secs();
        if second != self.last_second {
            self.last_second = second;
            let codes = self.screen == Screen::Main
                && self
                    .boxes
                    .session
                    .as_ref()
                    .is_some_and(|s| s.tab == Tab::Codes);
            if codes || self.show_trash {
                notify = true;
            }
            if self.screen == Screen::Unlock {
                let key = self.unlock_key();
                let wait = self.prefs.wait(&key, prefs::now());
                if wait > 0 || self.unlock_waiting {
                    notify = true;
                }
                self.unlock_waiting = wait > 0;
            } else {
                self.unlock_waiting = false;
            }
            let changed = self
                .boxes
                .session
                .as_ref()
                .is_some_and(|s| !s.conflict && !s.save_pending && s.disk.changed(&s.path));
            if changed && let Some(s) = self.boxes.session.as_mut() {
                s.conflict = true;
                notify = true;
            }
        }
        if let Some((fraction, at)) = self.audio_seek_pending
            && Instant::now() >= at
        {
            self.audio_seek_pending = None;
            self.audio_seek_to(fraction, cx);
            notify = true;
        }
        if let Some(audio) = self.audio.as_ref() {
            let position = audio.position();
            if position != self.audio_pos {
                self.audio_pos = position;
                notify = true;
            }
        } else {
            self.audio_pos = Duration::ZERO;
            self.audio_seek_pending = None;
        }
        if self.op_kind.is_some() || notify {
            cx.notify();
        }
    }

    pub fn poll_delay(&self) -> Duration {
        let active = self.op_kind.is_some()
            || self.pick_rx.is_some()
            || self.github_busy
            || self.github_rx.is_some()
            || self.preview_rx.is_some()
            || self.breach.running()
            || self.pending_saves > 0
            || self.pending_after_save.is_some()
            || self.ssh_rx.is_some()
            || self.qr_rx.is_some()
            || self.autotype_rx.is_some()
            || self.github_renewing.is_some()
            || self.github_recall_at.is_some()
            || self.update.busy()
            || !self.bridge.waiting.is_empty()
            || self.show_trash
            || self.unlock_waiting
            || (self.screen == Screen::Main
                && self
                    .boxes
                    .session
                    .as_ref()
                    .is_some_and(|s| s.tab == Tab::Codes))
            || self.audio_seek_pending.is_some()
            || self.audio.as_ref().is_some_and(|audio| audio.playing());
        if active {
            Duration::from_millis(80)
        } else {
            Duration::from_millis(200)
        }
    }

    fn poll_yubikey(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        if let Some(rx) = self.yubikey_rx.as_ref() {
            match rx.try_recv() {
                Ok(present) => {
                    self.yubikey = Some(present);
                    self.yubikey_rx = None;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.yubikey_rx = None;
                }
            }
        }
        let settings_open = self.screen == Screen::Main
            && self
                .boxes
                .session
                .as_ref()
                .is_some_and(|s| s.tab == Tab::Settings);
        if settings_open
            && self.yubikey_rx.is_none()
            && self
                .yubikey_probe_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
        {
            self.yubikey_probe_at = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("pandora-yubikey".into())
                .spawn(move || {
                    let _ = tx.send(pandora_core::shared::yubikey::present());
                })
                .is_ok()
            {
                self.yubikey_rx = Some(rx);
            }
        }
        let _ = cx;
        changed
    }

    pub(super) fn poll_pick(&mut self, cx: &mut Context<Self>) -> bool {
        let result = self.pick_rx.as_ref().and_then(|(_, rx)| rx.try_recv().ok());
        let Some(paths) = result else {
            return false;
        };
        let (kind, _) = self.pick_rx.take().unwrap();
        match kind {
            Pick::Files { folder } => {
                if !paths.is_empty() {
                    self.add_file_paths(paths, folder, cx);
                }
            }
            Pick::Keyfile(key) => {
                if let Some(path) = paths.first() {
                    self.pending_field = Some((key, path.display().to_string()));
                }
            }
            Pick::BoxFile => {
                if let Some(path) = paths.first() {
                    let text = path.display().to_string();
                    self.pending_field = Some(("unlock_path", text.clone()));
                    self.auth.unlock_path = text;
                    self.enter_unlock(cx);
                }
            }
            Pick::QrImage => {
                if let Some(path) = paths.first() {
                    self.import_qr_image(path, cx);
                }
            }
            Pick::Import => {
                if let Some(path) = paths.first() {
                    self.import_file(path, cx);
                }
            }
            Pick::FolderMirror => {
                if let Some(path) = paths.first() {
                    self.set_mirror_folder(path.clone(), cx);
                }
            }
            Pick::ShareOpen => {
                if let Some(path) = paths.first() {
                    self.share_file = Some(path.clone());
                    self.share_error = None;
                    self.pending_field = Some(("share_passphrase", String::new()));
                    self.show_share = true;
                    cx.notify();
                }
            }
            Pick::SshKey => {
                if let Some(path) = paths.first() {
                    let path = path.clone();
                    let (tx, rx) = mpsc::channel();
                    std::thread::Builder::new()
                        .name("pandora-key".into())
                        .spawn(move || {
                            let name = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Imported key")
                                .to_owned();
                            let result = std::fs::read_to_string(&path)
                                .map_err(|e| {
                                    tf(
                                        "could not read {name}: {error}",
                                        &[("name", &path.to_string_lossy()), ("error", &e)],
                                    )
                                })
                                .and_then(|text| {
                                    pandora_core::agent_core::import_openssh(&text, &name)
                                });
                            let _ = tx.send(result);
                        })
                        .ok();
                    self.ssh_rx = Some(rx);
                    cx.notify();
                }
            }
        }
        true
    }

    pub(super) fn poll_tasks(&mut self, cx: &mut Context<Self>) {
        loop {
            match self.task_rx.try_recv() {
                Ok(reply) => self.apply_task(reply, cx),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
    }

    fn apply_task(&mut self, reply: crate::shell::views::state::BoxReply, cx: &mut Context<Self>) {
        use crate::shell::views::state::BoxReply;
        match reply {
            BoxReply::Deleted { result } => match result {
                Ok(()) => self.set_status("Box file deleted", StatusKind::Saved),
                Err(error) => self.fail(tf(
                    "could not delete the box file: {error}",
                    &[("error", &error)],
                )),
            },
            BoxReply::Restored {
                path,
                edit_version,
                result,
            } => match result {
                Ok(vault) => {
                    let applied = self
                        .boxes
                        .session
                        .as_mut()
                        .filter(|s| s.path == path && s.edit_version == edit_version)
                        .map(|s| {
                            s.vault = vault;
                            s.dirty = false;
                            s.immediate = false;
                            s.last_edit = None;
                            s.seen();
                            s.edit_version = s.edit_version.wrapping_add(1);
                        })
                        .is_some();
                    if applied {
                        self.set_status("Previous version restored", StatusKind::Saved);
                        self.refresh_box_meta();
                    } else {
                        self.fail("The box changed while restoring");
                    }
                }
                Err(error) => self.fail(error),
            },
            BoxReply::Reloaded { path, result } => match result {
                Ok(vault) => {
                    if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                        s.selected = None;
                        s.editing_entry = None;
                        s.loaded_note = None;
                        s.note_cache.clear();
                        s.reveal.clear();
                        s.vault = vault;
                        s.dirty = false;
                        s.immediate = false;
                        s.last_edit = None;
                        self.pending_field = Some(("settings_box_name", s.vault.name.clone()));
                        s.edit_version = s.edit_version.wrapping_add(1);
                        s.seen();
                        self.reset_all_custom_fields();
                        self.previews.clear();
                        self.preview_rx = None;
                        self.audio = None;
                        self.find_notes = Default::default();
                        self.refresh_box_meta();
                        self.status = Some(crate::boxes::domain::Status {
                            at: Instant::now(),
                            text: "reloaded".into(),
                            kind: StatusKind::Saved,
                        });
                    }
                }
                Err(error) => self.fail(tf("disk box unreadable: {error}", &[("error", &error)])),
            },
            BoxReply::Exported { result } => match result {
                Ok(message) => self.set_status(message, StatusKind::Saved),
                Err(error) => self.fail(error),
            },
            BoxReply::Imported { path, result } => match result {
                Ok(bundle) => {
                    if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                        let placed =
                            pandora_core::shared::utils::import::land(&mut s.vault, bundle);
                        if placed.total() > 0 {
                            s.mark_now();
                        }
                        self.set_status(
                            tf("{n} records imported", &[("n", &placed.total())]),
                            StatusKind::Saved,
                        );
                    }
                }
                Err(error) => self.fail(error),
            },
            BoxReply::Shared { path, result } => match result {
                Ok(bundle) => {
                    if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
                        let placed =
                            pandora_core::shared::utils::import::land(&mut s.vault, bundle);
                        if placed.total() > 0 {
                            s.mark_now();
                        }
                        self.share_error = None;
                        self.set_status(
                            tf(
                                "{n} records opened from the share",
                                &[("n", &placed.total())],
                            ),
                            StatusKind::Saved,
                        );
                        self.show_share = false;
                    } else {
                        self.share_error = Some("That box left the screen".to_owned());
                    }
                }
                Err(error) => self.share_error = Some(error),
            },
        }
        cx.notify();
    }

    pub(super) fn poll_ssh(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.ssh_rx.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Err("Key import interrupted".to_owned()),
        };
        self.ssh_rx = None;
        match result {
            Ok(key) => {
                if let Some(s) = self.boxes.session.as_mut() {
                    s.vault.ssh_keys.push(key);
                    s.mark_dirty();
                }
                self.set_status("Key imported", StatusKind::Saved);
            }
            Err(e) => self.fail(e),
        }
        cx.notify();
        true
    }

    pub(super) fn poll_qr(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.qr_rx.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(t("the image could not be read").to_owned())
            }
        };
        self.qr_rx = None;
        self.show_qr = false;
        match result {
            Ok((name, seed)) => {
                self.land_code(name, seed, cx);
                self.set_status("Code read from the image", StatusKind::Saved);
            }
            Err(e) => self.fail(e),
        }
        cx.notify();
        true
    }

    pub(super) fn poll_autotype(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.autotype_rx.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Err(t(
                "this session cannot type for you — install xdotool (X11) or wtype (Wayland)",
            )
            .to_owned()),
        };
        self.autotype_rx = None;
        match result {
            Ok(()) => self.set_status("Typed into the focused window", StatusKind::Saved),
            Err(e) => self.fail(e),
        }
        cx.notify();
        true
    }

    pub(super) fn poll_github(&mut self, cx: &mut Context<Self>) -> bool {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = self.github_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(result) => events.push(result),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.github_rx = None;
            self.github_busy = false;
        }
        let any = !events.is_empty();
        for result in events {
            match result {
                Ok(GithubReply::Code(code, page, open)) => {
                    self.github_code = Some((code, page, open.clone()));
                    cx.open_url(&open);
                }
                Ok(GithubReply::Token(session)) => {
                    self.adopt_github(session);
                    self.github_code = None;
                    self.set_status("Signed in to GitHub", StatusKind::Saved);
                    self.fetch_repos(cx);
                }
                Ok(GithubReply::Repos(repos)) => {
                    self.github_repos = repos;
                }
                Ok(GithubReply::Boxes(boxes)) => {
                    self.github_boxes = boxes;
                }
                Ok(GithubReply::Opened(path, repo, file, sha)) => {
                    let key = prefs::box_key(&path.display().to_string());
                    let remote = prefs::Remote {
                        kind: prefs::GITHUB.to_owned(),
                        repo,
                        file,
                        sha,
                        folder: String::new(),
                        digest: String::new(),
                        stamp: 0,
                        read_only: false,
                        blocked: false,
                    };
                    self.prefs.remotes.insert(key, remote);
                    prefs::save_async(&self.prefs);
                    self.github_reply_open = Some(path);
                }
                Ok(GithubReply::Remote(reply)) => self.apply_remote(reply, cx),
                Err(e) => {
                    self.github_http_failed(e);
                }
            }
        }
        any
    }
}
