use std::sync::mpsc::{self, Receiver, TryRecvError};

use pandora_core::update::model::{Event, Info, Progress, State};

pub struct Update {
    pub state: State,
    pub info: Option<Info>,
    pub checked: bool,
    rx: Option<Receiver<Event>>,
    focused: Option<bool>,
}

pub enum Outcome {
    None,
    Failed(String),
    Installed { restart: bool },
}

impl Default for Update {
    fn default() -> Self {
        Self {
            state: State::Idle,
            info: None,
            checked: false,
            rx: None,
            focused: None,
        }
    }
}

impl Update {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    pub fn set_focus(&mut self, focused: bool) -> bool {
        let regained = self.focused == Some(false) && focused;
        self.focused = Some(focused);
        regained
    }

    pub fn check(&mut self) {
        if self.busy() {
            return;
        }
        self.state = State::Checking;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::Builder::new()
            .name("pandora-update-check".into())
            .spawn(move || {
                let event =
                    match pandora_core::update::github::check_current(env!("CARGO_PKG_VERSION")) {
                        Ok(found) => Event::Checked(found),
                        Err(why) => Event::Failed(why),
                    };
                let _ = tx.send(event);
            })
            .ok();
    }

    pub fn install(&mut self) {
        if self.busy() || self.info.is_none() {
            return;
        }
        self.state = State::Downloading(Progress::default());
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::Builder::new()
            .name("pandora-update-install".into())
            .spawn(move || {
                let event = match fetch(&tx) {
                    Ok(restart) => Event::Installed { restart },
                    Err(why) => Event::Failed(why),
                };
                let _ = tx.send(event);
            })
            .ok();
    }

    pub fn pump(&mut self) -> Outcome {
        let events: Vec<Event> = match self.rx.as_ref() {
            Some(rx) => rx.try_iter().collect(),
            None => return Outcome::None,
        };
        let finished = matches!(
            self.rx.as_ref().map(|rx| rx.try_recv()),
            Some(Err(TryRecvError::Disconnected))
        );
        let mut outcome = Outcome::None;
        for event in events {
            match event {
                Event::Checked(found) => {
                    self.info = found;
                    self.state = State::Idle;
                    self.checked = true;
                }
                Event::Progress(progress) => self.state = State::Downloading(progress),
                Event::Installed { restart } => {
                    self.info = None;
                    self.state = State::Idle;
                    outcome = Outcome::Installed { restart };
                }
                Event::Failed(why) => {
                    let installing = matches!(self.state, State::Downloading(_));
                    self.state = State::Failed(why.clone());
                    if installing {
                        outcome = Outcome::Failed(why);
                    }
                }
            }
        }
        if finished {
            self.rx = None;
        }
        outcome
    }
}

fn fetch(tx: &mpsc::Sender<Event>) -> Result<bool, String> {
    use pandora_core::update::github;
    use pandora_core::update::install;
    use pandora_core::update::model::channel;

    let releases = github::releases()?;
    let release = github::pick(&releases).ok_or("No release is published")?;
    let asset = github::asset(channel(), release)
        .ok_or("The newest release has no file this build can install")?;
    let text = github::sums_text(release)?;
    if let Some(key) = github::public_key() {
        match github::signature(release)? {
            Some(signature) => github::verify_signature(key, &text, &signature)?,
            None => {
                return Err(
                    "This release publishes no signature and this build needs one".to_owned(),
                );
            }
        }
    }
    let sums = github::parse_sums(&text);
    let dir = install::staging_dir()?;
    let staged = github::download(&asset.browser_download_url, &dir, |progress| {
        let _ = tx.send(Event::Progress(progress));
    })?;
    if let Err(why) = github::verify(&staged, &asset.name, &sums) {
        let _ = std::fs::remove_file(&staged);
        return Err(why);
    }
    install::install(&staged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_regained_focus_is_the_only_regain() {
        let mut update = Update::default();
        assert!(!update.set_focus(false));
        assert!(update.set_focus(true));
        assert!(!update.set_focus(true));
        assert!(!update.set_focus(false));
        assert!(update.set_focus(true));
    }

    #[test]
    fn a_check_result_lands_and_clears_the_worker() {
        let mut update = Update::default();
        let (tx, rx) = mpsc::channel();
        update.rx = Some(rx);
        tx.send(Event::Checked(Some(Info {
            latest: "0.2.0".to_owned(),
            url: "https://example.invalid".to_owned(),
            installable: true,
        })))
        .unwrap();
        drop(tx);
        assert!(matches!(update.pump(), Outcome::None));
        assert_eq!(update.info.as_ref().unwrap().latest, "0.2.0");
        assert!(update.checked);
        assert!(!update.busy());
    }
}
