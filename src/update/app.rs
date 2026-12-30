use gpui::Context;

use pandora_core::shared::i18n::{t, tf};

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::{App, ExitAction};

use super::domain::Outcome;

impl App {
    pub fn pump_update(&mut self) -> bool {
        match self.update.pump() {
            Outcome::None => self.update.busy(),
            Outcome::Failed(why) => {
                self.fail(tf(
                    "the update could not be installed: {error}",
                    &[("error", &why)],
                ));
                true
            }
            Outcome::Installed { restart } => {
                if restart {
                    self.update_restart = true;
                }
                self.set_status("Up to date", StatusKind::Saved);
                true
            }
        }
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        self.request_exit(ExitAction::InstallUpdate, cx);
    }

    pub(crate) fn complete_install(&mut self, cx: &mut Context<Self>) {
        let unsaved = self
            .boxes
            .session
            .as_ref()
            .is_some_and(|s| s.conflict || s.dirty);
        if unsaved {
            self.fail(t("save or settle the open box before updating"));
            cx.notify();
            return;
        }
        self.update.install();
        cx.notify();
    }

    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        self.update.check();
        cx.notify();
    }
}
