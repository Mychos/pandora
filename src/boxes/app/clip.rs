use std::time::Instant;

use gpui::Context;

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;
impl App {
    pub fn copy_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        self.copied = None;
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_owned()));
        self.clip_seconds = self.prefs.clip_clear;
        self.clip = Some(crate::boxes::domain::Clip {
            at: Instant::now(),
            digest: pandora_core::vault::crypto::digest(text.as_bytes()),
        });
        cx.notify();
    }

    pub fn take_back_clip(&mut self, cx: &mut Context<Self>) {
        self.copied = None;
        let Some(clip) = self.clip.take() else {
            return;
        };
        if let Some(item) = cx.read_from_clipboard()
            && let Some(text) = item.text()
            && pandora_core::vault::crypto::digest(text.as_bytes()) == clip.digest
        {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()));
        }
    }

    pub(super) fn sweep_clip(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.clip.as_ref() else {
            return;
        };
        if self.prefs.clip_clear == 0 {
            self.clip = None;
            return;
        }
        let remaining = self
            .prefs
            .clip_clear
            .saturating_sub(clip.at.elapsed().as_secs());
        if self.clip_seconds != remaining {
            self.clip_seconds = remaining;
            cx.notify();
        }
        if remaining == 0 {
            self.take_back_clip(cx);
            self.set_status(t("cleared the clipboard"), StatusKind::Info);
            cx.notify();
        }
    }
}
