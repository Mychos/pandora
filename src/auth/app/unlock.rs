use std::path::PathBuf;
use std::sync::mpsc;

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
        let path = self.auth.unlock_path.clone();
        self.prime_unlock_key(&path);
        cx.notify();
    }

    pub fn prime_unlock_key(&mut self, path: &str) {
        let path = path.trim().to_owned();
        if path.is_empty() {
            self.unlock_key = None;
            self.unlock_key_rx = None;
            return;
        }
        if self
            .unlock_key
            .as_ref()
            .is_some_and(|(cached, _)| cached == &path)
        {
            return;
        }
        if self
            .unlock_key_rx
            .as_ref()
            .is_some_and(|(pending, _)| pending == &path)
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let worker_path = path.clone();
        if std::thread::Builder::new()
            .name("pandora-box-key".into())
            .spawn(move || {
                let key = prefs::box_key(&worker_path);
                let _ = tx.send(key);
            })
            .is_ok()
        {
            self.unlock_key_rx = Some((path, rx));
        }
    }

    pub fn unlock_key(&mut self) -> String {
        let path = self.auth.unlock_path.clone();
        self.unlock_key_for(&path)
    }

    fn unlock_key_for(&mut self, path: &str) -> String {
        let path = path.trim().to_owned();
        if let Some((_, key)) = self
            .unlock_key
            .as_ref()
            .filter(|(cached, _)| cached == &path)
        {
            return key.clone();
        }
        self.prime_unlock_key(&path);
        String::new()
    }

    pub fn poll_unlock_key(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((_, rx)) = self.unlock_key_rx.as_ref() else {
            return false;
        };
        let key = match rx.try_recv() {
            Ok(key) => key,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.unlock_key_rx = None;
                self.unlock_after_key = None;
                self.fail("Could not check the box path");
                cx.notify();
                return true;
            }
        };
        let (path, _) = self.unlock_key_rx.take().unwrap();
        self.unlock_key = Some((path.clone(), key));
        let current = self.auth.unlock_path.trim().to_owned();
        let resume = current == path
            && self.screen == Screen::Unlock
            && self.unlock_after_key.as_deref() == Some(path.as_str());
        self.unlock_after_key = None;
        if resume {
            self.unlock(cx);
        }
        cx.notify();
        true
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
        if key.is_empty() {
            self.unlock_after_key = Some(path_text);
            cx.notify();
            return;
        }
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
                        let key = prefs::box_key(&path.display().to_string());
                        return Ok(OpOutcome::Entered(path.clone(), creds, vault, key));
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
                    let key = prefs::box_key(&path.display().to_string());
                    Ok(OpOutcome::Entered(path.clone(), creds, vault, key))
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
