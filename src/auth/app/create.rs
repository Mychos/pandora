use std::path::PathBuf;

use gpui::{Context, Window};

use crate::auth::domain::MIN_PASSWORD_LEN;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::shared::i18n::tf;
use pandora_core::vault::store::{self};

use super::*;
impl App {
    pub fn create_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let name = self.field_value("welcome_name", cx).trim().to_owned();
        let path_text = self.field_value("welcome_path", cx).trim().to_owned();
        let mut password = self.field_value("welcome_password", cx);
        let mut confirm = self.field_value("welcome_confirm", cx);
        let keyfile_path = self.field_value("welcome_keyfile", cx);
        let error = if name.is_empty() {
            Some("Give your box a name".to_owned())
        } else if path_text.is_empty() {
            Some("Choose a file path for the box".to_owned())
        } else if password.len() < MIN_PASSWORD_LEN {
            Some(tf(
                "master password must be at least {min} characters",
                &[("min", &MIN_PASSWORD_LEN)],
            ))
        } else if password != confirm {
            Some("Passwords don't match".to_owned())
        } else {
            None
        };
        if let Some(error) = error {
            self.fail(error);
            return;
        }
        let path = PathBuf::from(path_text);
        let _ = window;
        self.spawn_op(
            OpKind::Create,
            move || {
                let result = (|| {
                    let keyfile = read_keyfile(&keyfile_path)?;
                    let (creds, vault) = store::create(
                        &path,
                        &name,
                        &password,
                        keyfile.as_deref().map(|k| k.as_slice()),
                    )?;
                    let key = crate::settings::domain::box_key(&path.display().to_string());
                    Ok(OpOutcome::Entered(path.clone(), creds, vault, key))
                })();
                use zeroize::Zeroize;
                password.zeroize();
                confirm.zeroize();
                result
            },
            cx,
        );
    }
}
