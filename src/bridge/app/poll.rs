use std::path::PathBuf;
use std::time::Instant;

use gpui::Context;
use pandora_core::bridge::protocol::{Request, Response};
use pandora_core::bridge::serve;
use pandora_core::bridge::socket::Stream;
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::store;
use zeroize::Zeroizing;

use crate::boxes::domain::StatusKind;
use crate::bridge::domain::{APPROVAL, Bridge, Waiting};
use crate::settings::domain as prefs;
use crate::shell::views::state::{App, BoxReply, BridgeSave, BridgeUnlock};
impl App {
    pub fn forget_browser(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.prefs.browsers.len() {
            self.prefs.browsers.remove(index);
            prefs::save_async(&self.prefs);
        }
        cx.notify();
    }

    pub fn poll_bridge(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let mut notify = false;
        while let Ok(item) = self.bridge.rx.try_recv() {
            notify = true;
            let request = match item.request {
                Ok(request) => request,
                Err(message) => {
                    Bridge::reply(item.stream, item.id, &Response::Error { message });
                    continue;
                }
            };
            if !self.prefs.browsers.contains(&item.caller) {
                self.bridge.waiting.push(Waiting {
                    stream: item.stream,
                    caller: item.caller,
                    id: item.id,
                    request,
                    since: now,
                });
                continue;
            }
            self.answer_allowed(item.stream, item.id, request, cx);
        }
        let expired = self
            .bridge
            .waiting
            .iter()
            .any(|waiting| now.duration_since(waiting.since) >= APPROVAL);
        if expired {
            let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.bridge.waiting)
                .into_iter()
                .partition(|waiting| now.duration_since(waiting.since) >= APPROVAL);
            self.bridge.waiting = kept;
            for waiting in gone {
                Bridge::reply(
                    waiting.stream,
                    waiting.id,
                    &Response::Error {
                        message: t("the Pandora app did not answer in time").to_owned(),
                    },
                );
                notify = true;
            }
        }
        notify
    }

    pub(super) fn answer_allowed(
        &mut self,
        stream: Stream,
        id: Option<u64>,
        request: Request,
        cx: &mut Context<Self>,
    ) {
        if matches!(request, Request::Lock) {
            Bridge::reply(stream, id, &Response::Ok);
            self.lock(cx);
            self.set_status(t("locked from the browser"), StatusKind::Info);
            return;
        }
        self.deliver_request(stream, id, request, cx);
    }

    fn deliver_request(
        &mut self,
        stream: Stream,
        id: Option<u64>,
        request: Request,
        cx: &mut Context<Self>,
    ) -> bool {
        let request = match request {
            Request::Unlock { path, password } => {
                self.bridge_unlock(stream, id, path, password);
                return true;
            }
            other => other,
        };
        let (response, save_path) = self.bridge_answer(request);
        if let Some(path) = save_path
            && !matches!(response, Response::Error { .. })
        {
            return self.queue_bridge_save(path, stream, id, response, cx);
        }
        let saved = matches!(response, Response::Saved { .. });
        Bridge::reply(stream, id, &response);
        self.last_activity = Instant::now();
        if saved {
            self.set_status(t("saved from the browser"), StatusKind::Saved);
            cx.notify();
        }
        saved
    }

    fn bridge_unlock(&mut self, stream: Stream, id: Option<u64>, path: String, password: String) {
        if !self.prefs.unlock_from_browser {
            Bridge::reply(
                stream,
                id,
                &Response::Error {
                    message: serve::UNLOCK_OFF.to_owned(),
                },
            );
            return;
        }
        self.last_activity = Instant::now();
        let path = PathBuf::from(path);
        if let Some((name, count)) = self
            .bridge_named(&path)
            .map(|session| (session.vault.name.clone(), session.vault.logins.len()))
        {
            self.bridge.picked = Some(path);
            Bridge::reply(stream, id, &Response::Unlocked { name, count });
            return;
        }
        let key = prefs::box_key(&path.display().to_string());
        let wait = self.prefs.wait(&key, prefs::now());
        if wait > 0 {
            let message = tf("too many attempts — wait {wait} s", &[("wait", &wait)]);
            Bridge::reply(stream, id, &Response::Error { message });
            return;
        }
        let job = self.bridge_job.wrapping_add(1);
        self.bridge_job = job;
        self.bridge_unlocks.push(BridgeUnlock {
            job,
            stream,
            id,
            path: path.clone(),
            key,
        });
        let secret = Zeroizing::new(password);
        let worker_path = path;
        let tx = self.task_tx.clone();
        self.pending_tasks = self.pending_tasks.saturating_add(1);
        if std::thread::Builder::new()
            .name("pandora-bridge-unlock".into())
            .spawn(move || {
                let key = pandora_core::shared::yubikey::Usb;
                let factor =
                    pandora_core::shared::yubikey::present().then_some(&key as &dyn store::Factor);
                let result = store::open_with(&worker_path, &secret, None, factor);
                let _ = tx.send(BoxReply::BridgeUnlocked { job, result });
            })
            .is_err()
        {
            self.pending_tasks = self.pending_tasks.saturating_sub(1);
            if let Some(pending) = self
                .bridge_unlocks
                .iter()
                .position(|pending| pending.job == job)
                .map(|index| self.bridge_unlocks.remove(index))
            {
                Bridge::reply(
                    pending.stream,
                    pending.id,
                    &Response::Error {
                        message: "Opening a box is unavailable".to_owned(),
                    },
                );
            }
        }
    }

    fn queue_bridge_save(
        &mut self,
        path: std::path::PathBuf,
        stream: Stream,
        id: Option<u64>,
        response: Response,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(s) = self
            .boxes
            .session
            .as_mut()
            .filter(|s| s.path == path)
            .or_else(|| self.boxes.tabs.iter_mut().find(|s| s.path == path))
        else {
            Bridge::reply(
                stream,
                id,
                &Response::Error {
                    message: "That box is not open".to_owned(),
                },
            );
            return false;
        };
        if s.conflict {
            Bridge::reply(
                stream,
                id,
                &Response::Error {
                    message: "The box has a disk conflict".to_owned(),
                },
            );
            return false;
        }
        if !s.dirty && s.vault.seq > 0 {
            Bridge::reply(stream, id, &response);
            self.last_activity = Instant::now();
            return true;
        }
        let required = s.edit_version;
        let already = s.save_pending;
        let version = s.edit_version;
        let vault = s.snapshot();
        let creds = s.creds.clone();
        let disk = s.disk.clone();
        if !already {
            if !self.send_save(path.clone(), vault, creds, version, disk) {
                Bridge::reply(
                    stream,
                    id,
                    &Response::Error {
                        message: "Saving is unavailable".to_owned(),
                    },
                );
                return false;
            }
            if let Some(s) = self
                .boxes
                .session
                .as_mut()
                .filter(|s| s.path == path)
                .or_else(|| self.boxes.tabs.iter_mut().find(|s| s.path == path))
            {
                s.save_pending = true;
                s.save_version = version;
                s.save_failed = false;
            }
        }
        self.bridge_saves.push(BridgeSave {
            path,
            required,
            stream,
            id,
            response,
        });
        self.set_status(t("Saving from the browser…"), StatusKind::Info);
        cx.notify();
        true
    }

    pub fn resolve_bridge(&mut self, allow: bool, remember: bool, cx: &mut Context<Self>) {
        if self.bridge.waiting.is_empty() {
            return;
        }
        let waiting = self.bridge.waiting.remove(0);
        if !allow {
            Bridge::reply(
                waiting.stream,
                waiting.id,
                &Response::Error {
                    message: t("the Pandora app refused this browser").to_owned(),
                },
            );
            self.set_status(t("browser refused"), StatusKind::Info);
            cx.notify();
            return;
        }
        if remember && !self.prefs.browsers.contains(&waiting.caller) {
            self.prefs.browsers.push(waiting.caller.clone());
            prefs::save_async(&self.prefs);
        }
        if matches!(waiting.request, Request::Lock) {
            Bridge::reply(waiting.stream, waiting.id, &Response::Ok);
            self.lock(cx);
            self.set_status(t("locked from the browser"), StatusKind::Info);
            return;
        }
        let saved = self.deliver_request(waiting.stream, waiting.id, waiting.request, cx);
        if !saved {
            self.set_status("Browser allowed to read this box", StatusKind::Saved);
            cx.notify();
        }
    }
}
