use gpui::Context;

use crate::shell::views::state::{App, OpKind, OpOutcome};
use pandora_core::vault::store;

use super::*;
impl App {
    pub fn enrol_key(&mut self, enrol: bool, cx: &mut Context<Self>) {
        if self.op_kind.is_some() {
            return;
        }
        let Some(path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            return;
        };
        let mut password = self.field_value("key_password", cx);
        let keyfile_path = self.field_value("key_keyfile", cx);
        self.spawn_op(
            OpKind::EnrolKey,
            move || {
                let result = (|| {
                    if password.is_empty() {
                        return Err("Enter the master password".to_owned());
                    }
                    let keyfile = read_keyfile(&keyfile_path)?;
                    let answer = pandora_core::shared::yubikey::respond(&store::challenge(&path)?)?;
                    let factor = Answered(&answer);
                    let (opened, _) = store::open_with(
                        &path,
                        &password,
                        keyfile.as_deref().map(|k| k.as_slice()),
                        Some(&factor),
                    )
                    .map_err(|_| {
                        "The master password is incorrect, this box needs its keyfile or its key, or its file changed"
                            .to_owned()
                    })?;
                    let keeps = opened.needs_keyfile().unwrap_or(false);
                    let creds = store::rotate(
                        &opened,
                        &password,
                        keyfile.as_deref().map(|k| k.as_slice()).filter(|_| keeps),
                        enrol.then_some(answer.as_slice()),
                    )?;
                    Ok(OpOutcome::KeyChanged(path.clone(), creds, enrol))
                })();
                use zeroize::Zeroize;
                password.zeroize();
                result
            },
            cx,
        );
    }
}
