use gpui::Context;

use crate::settings::domain as prefs;
use crate::shell::views::state::App;
impl App {
    pub fn set_clip_clear(&mut self, value: u64, cx: &mut Context<Self>) {
        self.prefs.clip_clear = value.min(prefs::MAX_CLIP_CLEAR);
        prefs::save_async(&self.prefs);
        cx.notify();
    }

    pub fn set_lock_after(&mut self, value: u64, cx: &mut Context<Self>) {
        self.prefs.lock_after = value.min(prefs::MAX_LOCK_AFTER);
        prefs::save_async(&self.prefs);
        cx.notify();
    }
}
