use std::sync::Arc;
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
        if self.audio.as_ref().is_none_or(|audio| audio.entry != id) {
            self.audio = Some(crate::drive::app::player::Audio::open(
                id.to_owned(),
                &bytes,
                self.audio_level,
                self.audio_muted,
            ));
        }
        if let Some(audio) = self.audio.as_mut() {
            if audio.ended() {
                audio.seek(&bytes, Duration::ZERO);
            }
            audio.toggle();
        }
        cx.notify();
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
