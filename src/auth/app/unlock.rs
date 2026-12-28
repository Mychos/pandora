use std::path::PathBuf;

use gpui::Context;

use crate::boxes::domain::Screen;
use crate::settings::domain as prefs;
use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::shared::i18n::tf;
use pandora_core::vault::store::{self};

use super::*;
impl App {
    pub fn enter_unlock(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Unlock;
        self.auth.unlock_focus = true;
        cx.notify();
    }

    pub fn unlock_key(&mut self) -> String {
        let path = self.auth.unlock_path.clone();
        self.unlock_key_for(&path)
    }

    fn unlock_key_for(&mut self, path: &str) -> String {
        let path = path.trim().to_owned();
        if self
            .unlock_key
            .as_ref()
            .is_none_or(|(cached, _)| cached != &path)
        {
            let key = prefs::box_key(&path);
            self.unlock_key = Some((path, key));
        }
        self.unlock_key
            .as_ref()
            .map(|(_, key)| key.clone())
            .unwrap_or_default()
    }

    pub fn unlock(&mut self, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let path_text = self.field_value("unlock_path", cx).trim().to_owned();
        if path_text.is_empty() {
            self.fail("Enter the box path");
            return;
        }
        let key = self.unlock_key_for(&path_text);
        let wait = self.prefs.wait(&key, prefs::now());
        if wait > 0 {
            self.fail(tf("too many attempts — wait {wait} s", &[("wait", &wait)]));
            return;
        }
        let path = PathBuf::from(&path_text);
        self.auth.unlock_path = path_text;
        let mut password = self.field_value("unlock_password", cx);
        let mut code = self.field_value("unlock_code", cx);
        let keyfile_path = self.field_value("unlock_keyfile", cx);
        self.spawn_op(
            OpKind::Unlock,
            move || {
                let result = (|| {
                    if !code.trim().is_empty() {
                        let (creds, vault) = store::open_with_code(&path, code.trim())?;
                        return Ok(OpOutcome::Entered(path.clone(), creds, vault));
                    }
                    let keyfile = read_keyfile(&keyfile_path)?;
                    let key = pandora_core::shared::yubikey::Usb;
                    let factor = pandora_core::shared::yubikey::present()
                        .then_some(&key as &dyn store::Factor);
                    let (creds, vault) = store::open_with(
                        &path,
                        &password,
                        keyfile.as_deref().map(|k| k.as_slice()),
                        factor,
                    )?;
                    Ok(OpOutcome::Entered(path.clone(), creds, vault))
                })();
                use zeroize::Zeroize;
                password.zeroize();
                code.zeroize();
                result
            },
            cx,
        );
    }
}

pub(super) struct Answered<'a>(pub(super) &'a [u8]);

impl store::Factor for Answered<'_> {
    fn respond(&self, _challenge: &[u8]) -> Result<Vec<u8>, String> {
        Ok(self.0.to_vec())
    }
}
