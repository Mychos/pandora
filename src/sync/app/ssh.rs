use std::sync::mpsc;

use gpui::{Context, Window};

use crate::boxes::domain::StatusKind;
use crate::settings::domain::{self as prefs};
use crate::shell::views::state::{App, Pick};
impl App {
    pub fn pick_ssh_key(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() || self.ssh_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::SshKey, rx));
        cx.notify();
    }

    pub fn toggle_ssh_allowed(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut()
            && let Some(key) = s.vault.ssh_keys.iter_mut().find(|k| k.id == id)
        {
            key.allowed = !key.allowed;
            key.touched(pandora_core::vault::model::now_secs());
            s.mark_dirty();
        }
        cx.notify();
    }

    pub fn edit_ssh_key(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((name, comment)) = self.boxes.session.as_ref().and_then(|s| {
            s.vault
                .ssh_keys
                .iter()
                .find(|k| k.id == id)
                .map(|k| (k.name.clone(), k.comment.clone()))
        }) else {
            return;
        };
        self.ssh_editing = Some(id.to_owned());
        self.set_field("ssh_key_name", &name, window, cx);
        self.set_field("ssh_key_comment", &comment, window, cx);
        cx.notify();
    }

    pub fn save_ssh_key(&mut self, id: &str, cx: &mut Context<Self>) {
        let name = self.field_value("ssh_key_name", cx).trim().to_owned();
        if name.is_empty() {
            self.fail("Give the key a name");
            return;
        }
        let comment = self.field_value("ssh_key_comment", cx).trim().to_owned();
        if let Some(s) = self.boxes.session.as_mut()
            && let Some(key) = s.vault.ssh_keys.iter_mut().find(|k| k.id == id)
        {
            key.name = name;
            key.comment = comment;
            key.touched(pandora_core::vault::model::now_secs());
            s.mark_dirty();
        }
        self.ssh_editing = None;
        cx.notify();
    }

    pub fn cancel_ssh_key(&mut self, cx: &mut Context<Self>) {
        self.ssh_editing = None;
        cx.notify();
    }

    pub fn add_ssh_key(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut() {
            let n = s.vault.ssh_keys.len() + 1;
            let comment = s.vault.name.clone();
            let key = pandora_core::vault::model::SshKey::make(
                pandora_core::vault::model::now_secs(),
                &format!("Key {n}"),
                &comment,
            );
            s.vault.ssh_keys.push(key);
            s.mark_dirty();
        }
        cx.notify();
    }

    pub fn delete_ssh_key(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut()
            && let Some(pos) = s.vault.ssh_keys.iter().position(|k| k.id == id)
        {
            s.vault.ssh_keys.remove(pos);
            s.mark_dirty();
        }
        cx.notify();
    }

    pub fn copy_ssh_key(&mut self, id: &str, cx: &mut Context<Self>) {
        let line = self.boxes.session.as_ref().and_then(|s| {
            s.vault
                .ssh_keys
                .iter()
                .find(|k| k.id == id)
                .map(pandora_core::agent_core::public_line)
        });
        if let Some(line) = line {
            self.copy_text(&line, cx);
            self.set_status(
                "Public key copied — paste it into remote's authorized_keys",
                StatusKind::Saved,
            );
        }
        cx.notify();
    }

    pub fn toggle_ssh_agent(&mut self, cx: &mut Context<Self>) {
        self.prefs.ssh_agent = !self.prefs.ssh_agent;
        prefs::save_async(&self.prefs);
        cx.notify();
    }
}
