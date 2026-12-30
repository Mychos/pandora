use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use gpui::Context;

use crate::drive::domain::{self as preview};
use crate::shell::views::state::App;

impl App {
    pub fn audio_seek_to(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let Some(entry) = self.audio.as_ref().map(|a| a.entry.clone()) else {
            return;
        };
        let Some(bytes) = self.audio_bytes(&entry) else {
            return;
        };
        if let Some(audio) = self.audio.as_mut().filter(|a| a.entry == entry)
            && let Some(total) = audio.total
        {
            let target = Duration::from_secs_f32(total.as_secs_f32() * fraction.clamp(0.0, 1.0));
            audio.seek(&bytes, target);
        }
        cx.notify();
    }

    fn audio_bytes(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        match &self.previews.get(id)?.data {
            preview::Preview::Audio { bytes } => Some(Arc::clone(bytes)),
            _ => None,
        }
    }

    pub fn audio_toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(bytes) = self.audio_bytes(id) else {
            return;
        };
        if self.audio_loading.as_deref() == Some(id) {
            return;
        }
        if self.audio.as_ref().is_none_or(|audio| audio.entry != id) {
            let id_owned = id.to_owned();
            let worker_id = id_owned.clone();
            let worker_bytes = Arc::clone(&bytes);
            let level = self.audio_level;
            let muted = self.audio_muted;
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("pandora-audio".into())
                .spawn(move || {
                    let audio = crate::drive::app::player::Audio::open(
                        worker_id.clone(),
                        &worker_bytes,
                        level,
                        muted,
                    );
                    let _ = tx.send((worker_id, audio));
                })
                .is_ok()
            {
                self.audio = None;
                self.audio_loading = Some(id_owned);
                self.audio_rx = Some(rx);
                cx.notify();
            }
            return;
        }
        if let Some(audio) = self.audio.as_mut() {
            if audio.ended() {
                audio.seek(&bytes, Duration::ZERO);
            }
            audio.toggle();
        }
        cx.notify();
    }

    pub fn poll_audio(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.audio_rx.as_ref() else {
            return false;
        };
        let (id, audio) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.audio_rx = None;
                self.audio_loading = None;
                self.fail("The audio could not be opened");
                cx.notify();
                return true;
            }
        };
        self.audio_rx = None;
        self.audio_loading = None;
        let still_open = self
            .boxes
            .session
            .as_ref()
            .is_some_and(|s| s.editing_entry.as_deref() == Some(id.as_str()));
        if still_open {
            if audio.failed.is_none() {
                audio.toggle();
            }
            self.audio = Some(audio);
        }
        cx.notify();
        true
    }

    pub fn audio_skip(&mut self, id: &str, seconds: f32, cx: &mut Context<Self>) {
        let Some(bytes) = self.audio_bytes(id) else {
            return;
        };
        if let Some(audio) = self.audio.as_mut().filter(|a| a.entry == id) {
            audio.skip(&bytes, seconds);
        }
        cx.notify();
    }

    pub fn audio_mute(&mut self, cx: &mut Context<Self>) {
        self.audio_muted = !self.audio_muted;
        if let Some(audio) = self.audio.as_ref() {
            audio.set_volume(self.audio_level, self.audio_muted);
        }
        cx.notify();
    }
}
