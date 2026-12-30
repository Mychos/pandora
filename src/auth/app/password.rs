use gpui::Context;

use crate::auth::domain::MIN_PASSWORD_LEN;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::shared::i18n::tf;
use pandora_core::vault::store;

use super::*;
impl App {
    pub fn change_password(&mut self, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let Some(path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            return;
        };
        let mut current = self.field_value("change_current", cx);
        let mut new = self.field_value("change_new", cx);
        let mut confirm = self.field_value("change_confirm", cx);
        let keyfile_path = self.field_value("change_keyfile", cx);
        let erase_remote = false;
        self.spawn_op(OpKind::ChangePassword, move || {
            let result = (|| {
                if current.is_empty() { return Err("Enter your current master password".to_owned()); }
                if new.len() < MIN_PASSWORD_LEN {
                    return Err(tf("new password must be at least {min} characters", &[("min", &MIN_PASSWORD_LEN)]));
                }
                if new != confirm { return Err("New passwords don't match".to_owned()); }
                let keyfile = read_keyfile(&keyfile_path)?;
                let (opened, _) = store::open(&path, &current, keyfile.as_deref().map(|k| k.as_slice()))
                    .map_err(|_| "Current master password is incorrect, this box needs its keyfile, or its file changed".to_owned())?;
                let keeps = opened.needs_keyfile().unwrap_or(false);
                let creds = store::rotate(
                    &opened,
                    &new,
                    keyfile.as_deref().map(|k| k.as_slice()).filter(|_| keeps),
                    None,
                )?;
                Ok(OpOutcome::PasswordChanged(path.clone(), creds, erase_remote))
            })();
            use zeroize::Zeroize;
            current.zeroize();
            new.zeroize();
            confirm.zeroize();
            result
        }, cx);
    }
}
