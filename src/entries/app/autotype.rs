use std::sync::mpsc;

use gpui::Context;

use crate::boxes::domain::StatusKind;
use crate::shell::views::state::App;
use pandora_core::shared::autotype;
use pandora_core::shared::i18n::{t, tf};

impl App {
    pub fn autotype_selected(&mut self, cx: &mut Context<Self>) {
        if self.autotype_rx.is_some() {
            return;
        }
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let Some(id) = s.selected.clone() else {
            self.fail("Select the login to type first");
            return;
        };
        let Some(login) = s.vault.logins.iter().find(|l| l.id == id).cloned() else {
            self.fail("Select a login to type");
            return;
        };
        let values = match autotype::values(&s.vault, &login) {
            Ok(values) => values,
            Err(e) => {
                self.fail(e);
                return;
            }
        };
        let template = if login.sequence.trim().is_empty() {
            autotype::DEFAULT
        } else {
            login.sequence.as_str()
        };
        let steps = match autotype::expand(template, &values) {
            Ok(steps) => steps,
            Err(e) => {
                self.fail(e);
                return;
            }
        };
        let wanted_window = login.window.clone();
        let name = login.name.clone();
        self.set_status(
            tf(
                "typing {name} in {seconds} s — click the field now",
                &[("name", &name), ("seconds", &autotype::LEAD.as_secs())],
            ),
            StatusKind::Info,
        );
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-type".into())
            .spawn(move || {
                let result = (|| -> Result<(), String> {
                    if !wanted_window.trim().is_empty()
                        && let Some(title) = autotype::active_window_title()
                        && !autotype::window_matches(&wanted_window, &title)
                    {
                        return Err(tf(
                            "typing into {title} — it does not match {wanted}",
                            &[("title", &title), ("wanted", &wanted_window)],
                        ));
                    }
                    let Some(backend) = autotype::pick() else {
                        return Err(t(
                            "no way to type on this session — install xdotool (X11) or wtype (Wayland)",
                        )
                        .to_owned());
                    };
                    std::thread::sleep(autotype::LEAD);
                    for step in steps {
                        backend.send(&step)?;
                    }
                    Ok(())
                })();
                let _ = tx.send(result);
            })
            .ok();
        self.autotype_rx = Some(rx);
        cx.notify();
    }
}
