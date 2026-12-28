use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::Context;
use pandora_core::shared::i18n::{t, tf};
use pandora_core::shared::remember;
use pandora_core::vault::model::now_secs;

use crate::boxes::domain::StatusKind;
use crate::settings::domain as prefs;
use crate::shell::views::state::App;

const RENEW_RETRY: Duration = Duration::from_secs(60);
const RECALL_RETRY: u64 = 60;
const RECALL_TRIES: u8 = 5;

impl App {
    pub fn recall_github(&mut self) {
        if !self.prefs.remember {
            self.github_recall_at = None;
            return;
        }
        match remember::load() {
            Ok(Some(kept)) => {
                self.apply_github_credential(kept);
                self.github_recall_at = None;
                self.github_recalls = 0;
            }
            Ok(None) => {
                self.github_recall_at = None;
                self.github_recalls = 0;
            }
            Err(_) => {
                self.github_recalls = self.github_recalls.saturating_add(1);
                self.github_recall_at =
                    (self.github_recalls < RECALL_TRIES).then(|| now_secs() + RECALL_RETRY);
            }
        }
    }

    pub fn poll_github_keyring(&mut self) -> bool {
        if self.prefs.remember
            && self.github_token.is_none()
            && self.github_refresh.is_none()
            && self.github_recall_at.is_some_and(|at| at <= now_secs())
        {
            self.recall_github();
            true
        } else {
            false
        }
    }

    fn apply_github_credential(&mut self, kept: String) {
        let mut lines = kept.split('\n');
        let first = lines.next().unwrap_or_default();
        if first.starts_with(pandora_core::github_sync::REFRESH_PREFIX) {
            self.github_refresh = Some(zeroize::Zeroizing::new(first.to_owned()));
            return;
        }
        self.github_token = (!first.is_empty()).then(|| zeroize::Zeroizing::new(first.to_owned()));
        self.github_refresh = lines
            .next()
            .filter(|token| !token.is_empty())
            .map(|token| zeroize::Zeroizing::new(token.to_owned()));
        self.github_expires = None;
        self.github_renewed_once = false;
    }

    pub fn github_credential(&self) -> String {
        let access = self.github_token.as_deref().map_or("", |t| t.as_str());
        match &self.github_refresh {
            Some(refresh) => format!("{access}\n{}", refresh.as_str()),
            None => access.to_owned(),
        }
    }

    pub fn adopt_github(&mut self, session: pandora_core::github_sync::Session) {
        self.github_token = Some(session.access);
        self.github_refresh = session.refresh;
        self.github_expires = session.expires_at;
        self.github_renewed_once = self.github_expires.is_none();
        self.github_renewing = None;
        self.github_renew_at = None;
        self.github_recall_at = None;
        self.github_recalls = 0;
        if self.prefs.remember
            && let Err(e) = remember::save(&self.github_credential())
        {
            self.fail(e);
        }
    }

    pub fn clear_github(&mut self) {
        self.github_token = None;
        self.github_refresh = None;
        self.github_expires = None;
        self.github_renewed_once = false;
        self.github_code = None;
        self.github_repos.clear();
        self.github_boxes.clear();
        self.github_repo = None;
        self.github_renewing = None;
        self.github_renew_at = None;
    }

    pub fn toggle_github_remember(&mut self, cx: &mut Context<Self>) {
        self.prefs.remember = !self.prefs.remember;
        prefs::save_async(&self.prefs);
        let signed = self.github_token.is_some() || self.github_refresh.is_some();
        let result = if self.prefs.remember {
            if signed {
                remember::save(&self.github_credential())
            } else {
                Ok(())
            }
        } else {
            remember::forget()
        };
        match result {
            Ok(()) => self.set_status(
                if self.prefs.remember {
                    "This session will be here next time"
                } else {
                    "This session is no longer remembered"
                },
                StatusKind::Saved,
            ),
            Err(e) => self.fail(e),
        }
        cx.notify();
    }

    pub fn renew_github(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.github_renewing.take() {
            match rx.try_recv() {
                Ok(Ok(session)) => {
                    self.adopt_github(session);
                    changed = true;
                }
                Ok(Err(e)) if pandora_core::github_sync::expired(&e) => {
                    self.clear_github();
                    let _ = remember::forget();
                    self.fail(e);
                    changed = true;
                }
                Ok(Err(_)) => {
                    self.github_renew_at = Some(Instant::now() + RENEW_RETRY);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.github_renewing = Some(rx);
                    return changed;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.github_renew_at = Some(Instant::now() + RENEW_RETRY);
                }
            }
        }
        let Some(refresh) = self.github_refresh.clone() else {
            return changed;
        };
        let now = Instant::now();
        if self.github_token.is_none() && self.github_renewing.is_none() {
            // A bare refresh token left by an older sign-in has no bearer yet.
        } else if self.github_token.is_none() {
            return changed;
        }
        if self.github_renew_at.is_some_and(|at| at > now) {
            return changed;
        }
        match self.github_expires {
            Some(at) if at > now + pandora_core::github_sync::RENEW_WINDOW => return changed,
            None if self.github_renewed_once => return changed,
            _ => {}
        }
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-renew-github".into())
            .spawn(move || {
                let _ = tx.send(pandora_core::github_sync::refresh(&refresh));
            })
            .ok();
        self.github_renewing = Some(rx);
        changed
    }

    pub fn github_auto_push(&mut self, cx: &mut Context<Self>) {
        if self.github_busy || self.github_rx.is_some() || self.github_token.is_none() {
            return;
        }
        let now = Instant::now();
        if self.github_quota.held(now).is_some()
            || self.github_quota.spent(now) >= pandora_core::github_sync::WRITE_LIMIT
        {
            return;
        }
        let due = self.boxes.session.as_ref().is_some_and(|s| {
            !s.conflict
                && s.remote
                    .as_ref()
                    .is_some_and(|remote| remote.kind == prefs::GITHUB)
                && s.push_at.is_some_and(|at| at <= now)
        });
        if due {
            self.github_push_with(None, cx);
        }
    }

    pub(super) fn retry_github(&mut self, path: &std::path::Path, now: Instant) {
        if let Some(s) = self.boxes.session.as_mut().filter(|s| s.path == path) {
            s.push_at = Some(now + pandora_core::github_sync::PUSH_BACKOFF);
        }
    }

    pub(crate) fn github_http_failed(&mut self, why: String) -> bool {
        if pandora_core::github_sync::expired(&why) && self.github_refresh.is_some() {
            self.github_expires = Some(Instant::now());
            self.github_renew_at = None;
            self.set_status(t("the session ran out — renewing it"), StatusKind::Info);
            return true;
        }
        self.fail(why);
        false
    }

    pub fn github_write_refused(&mut self, path: &std::path::Path, secs: u64) {
        let now = Instant::now();
        self.github_quota.hold(secs, now);
        self.retry_github(path, now);
        self.fail(tf(
            "GitHub is not accepting writes for {minutes} min — sending resumes after that",
            &[("minutes", &secs.div_ceil(60))],
        ));
    }
}
