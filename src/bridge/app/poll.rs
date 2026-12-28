use std::time::Instant;

use gpui::Context;
use pandora_core::bridge::protocol::{Request, Response};
use pandora_core::bridge::socket::Stream;
use pandora_core::shared::i18n::t;

use crate::boxes::domain::StatusKind;
use crate::bridge::domain::{APPROVAL, Bridge, Waiting};
use crate::settings::domain as prefs;
use crate::shell::views::state::App;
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
        let response = self.bridge_answer(request);
        let saved = matches!(response, Response::Saved { .. });
        Bridge::reply(stream, id, &response);
        self.last_activity = Instant::now();
        if saved {
            self.set_status(t("saved from the browser"), StatusKind::Saved);
            cx.notify();
        }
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
        let response = self.bridge_answer(waiting.request);
        let saved = matches!(response, Response::Saved { .. });
        Bridge::reply(waiting.stream, waiting.id, &response);
        self.set_status(
            if saved {
                "Saved from the browser"
            } else {
                "Browser allowed to read this box"
            },
            StatusKind::Saved,
        );
        cx.notify();
    }
}
