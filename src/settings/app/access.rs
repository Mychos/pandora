use gpui::Context;
use zeroize::Zeroize;

use crate::auth::domain::MIN_PASSWORD_LEN;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::store;

impl App {
    pub fn add_access(&mut self, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let Some((path, creds)) = self
            .boxes
            .session
            .as_ref()
            .map(|s| (s.path.clone(), s.creds.clone()))
        else {
            return;
        };
        let name = self.field_value("access_name", cx).trim().to_owned();
        let mut password = self.field_value("access_password", cx);
        if name.is_empty() {
            password.zeroize();
            self.fail(t("enter a name for this password"));
            cx.notify();
            return;
        }
        if password.len() < MIN_PASSWORD_LEN {
            password.zeroize();
            self.fail(tf(
                "new password must be at least {min} characters",
                &[("min", &MIN_PASSWORD_LEN)],
            ));
            cx.notify();
            return;
        }
        self.spawn_op(
            OpKind::AddAccess,
            move || {
                let result = (|| {
                    let mut creds = creds;
                    let id = store::add_password(&mut creds, &password)?;
                    Ok(OpOutcome::AccessAdded(path, creds, id, name))
                })();
                password.zeroize();
                result
            },
            cx,
        );
    }

    pub fn revoke_access(&mut self, id: String, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let Some((path, creds)) = self
            .boxes
            .session
            .as_ref()
            .map(|s| (s.path.clone(), s.creds.clone()))
        else {
            return;
        };
        self.spawn_op(
            OpKind::RevokeAccess,
            move || {
                let creds = store::revoke(&creds, &id)?;
                Ok(OpOutcome::AccessRevoked(path, creds, id))
            },
            cx,
        );
    }
}
