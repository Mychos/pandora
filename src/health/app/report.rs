use crate::shell::views::state::App;
use pandora_core::vault::health::{Concern, Finding, Report, report};

impl App {
    /// The box the lookup's answers belong to: a digest of the path, so nothing
    /// here spells one.
    fn breach_key(&self) -> Option<String> {
        let s = self.boxes.session.as_ref()?;
        Some(pandora_core::vault::crypto::digest(
            s.path.to_string_lossy().as_bytes(),
        ))
    }

    /// Land a finished breach lookup and keep ticking while one is out.
    pub fn poll_breach(&mut self) -> bool {
        if !self.prefs.breach_check || self.boxes.session.is_none() {
            let had = self.breach.running()
                || !self.breach.found.is_empty()
                || self.breach.error.is_some();
            self.breach.clear();
            return had;
        }
        let before = (
            self.breach.running(),
            self.breach.found.len(),
            self.breach.asked,
            self.breach.error.is_some(),
        );
        self.breach.pump(|| {});
        let after = (
            self.breach.running(),
            self.breach.found.len(),
            self.breach.asked,
            self.breach.error.is_some(),
        );
        before != after
    }

    pub fn health_report(&mut self) -> Option<Report> {
        if !self.prefs.breach_check {
            self.breach.clear();
        }
        if self.prefs.breach_check
            && let Some(key) = self.breach_key()
            && !self.breach.covers(&key)
            && let Some(vault) = self.boxes.session.as_ref().map(|s| &s.vault)
        {
            self.breach.start(&key, vault);
        }
        let (path, revision) = {
            let s = self.boxes.session.as_ref()?;
            (s.path.clone(), s.edit_version)
        };
        let day = pandora_core::vault::model::now_secs() / 86_400;
        let fresh = self
            .health_cache
            .as_ref()
            .is_some_and(|(cached, rev, cached_day, _)| {
                cached == &path && *rev == revision && *cached_day == day
            });
        if !fresh {
            if self.health_rx.is_none()
                && let Some(vault) = self.boxes.session.as_ref().map(|s| s.vault.clone())
            {
                let (tx, rx) = std::sync::mpsc::channel();
                let worker_path = path.clone();
                if std::thread::Builder::new()
                    .name("pandora-health".into())
                    .spawn(move || {
                        let report = report(&vault);
                        let _ = tx.send((worker_path, revision, day, report));
                    })
                    .is_ok()
                {
                    self.health_rx = Some(rx);
                }
            }
            return None;
        }
        let mut report = self.health_cache.as_ref()?.3.clone();
        if self.prefs.breach_check
            && let Some(key) = self.breach_key()
            && self.breach.covers(&key)
            && let Some(vault) = self.boxes.session.as_ref().map(|s| &s.vault)
        {
            for (id, count) in &self.breach.found {
                if let Some(it) = vault.any(id) {
                    report.add(Finding {
                        id: id.clone(),
                        name: it.name().to_owned(),
                        kind: it.kind(),
                        concern: Concern::Breached(*count),
                    });
                }
            }
        }
        Some(report)
    }

    pub fn poll_health(&mut self) -> bool {
        let Some(rx) = self.health_rx.as_ref() else {
            return false;
        };
        match rx.try_recv() {
            Ok(cache) => {
                self.health_rx = None;
                self.health_cache = Some(cache);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.health_rx = None;
                true
            }
        }
    }
}
