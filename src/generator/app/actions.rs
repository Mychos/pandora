use crate::boxes::domain::StatusKind;
use crate::generator::domain as recipe;
use crate::shell::views::state::App;
use gpui::{Context, Window};
impl App {
    pub fn ensure_password(&mut self) {
        if self.generator.out.is_empty() || self.generator.recipe != self.generator.last {
            self.forge_password();
        }
    }

    pub fn forge_password(&mut self) {
        let recipe = self.generator.recipe;
        self.generator.out = recipe::generate(&recipe);
        self.generator.last = recipe;
    }

    pub fn copy_generated(&mut self, cx: &mut Context<Self>) {
        let text = self.generator.out.to_string();
        if text.is_empty() {
            return;
        }
        self.copy_text(&text, cx);
        self.set_status("Password copied", StatusKind::Saved);
        cx.notify();
    }

    pub fn apply_generated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.generator.entry.clone() else {
            return;
        };
        let out = recipe::generate(&self.generator.recipe);
        if let Some(s) = self.boxes.session.as_mut()
            && let Some(it) = s.vault.logins.iter_mut().find(|l| l.id == id)
        {
            it.set_password(out.as_str());
            it.touched(pandora_core::vault::model::now_secs());
            s.reveal
                .insert((id.clone(), crate::boxes::domain::Field::Password));
            s.commit_now(&id);
        }
        self.generator.entry = None;
        self.set_field("entry_password", &out, window, cx);
        cx.notify();
    }
}
