use super::*;
use crate::drive::domain::{DriveCache, DriveTreeCache};
use crate::entries::domain::{Axis, Projection, View};
use crate::settings::domain::Remote;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::Credentials;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
pub struct Session {
    pub path: PathBuf,
    pub key: String,
    pub creds: Credentials,
    pub vault: Vault,
    pub dirty: bool,
    pub immediate: bool,
    pub last_edit: Option<Instant>,
    pub drafts: HashSet<String>,
    pub save_failed: bool,
    pub save_pending: bool,
    pub edit_version: u64,
    pub save_version: u64,
    pub conflict: bool,
    pub push_at: Option<Instant>,
    pub(crate) disk: crate::boxes::domain::disk::Disk,
    pub remote: Option<Remote>,
    pub selected: Option<String>,
    pub search: String,
    pub last_delete: Option<String>,
    pub reveal: HashSet<(String, Field)>,
    pub show_new: bool,
    pub show_qr: bool,
    pub editing_entry: Option<String>,
    pub editing_folder: Option<String>,
    pub new_folder: Option<NewFolder>,
    pub moving_entry: Option<String>,
    pub tab: Tab,
    pub folder: Option<String>,
    pub collapsed: HashSet<String>,
    pub view: View,
    pub axis: Axis,
    pub at: Vec<String>,
    pub loaded_note: Option<String>,
    pub entries: Option<Projection>,
    pub drive_cache: Option<DriveCache>,
    pub drive_tree: Option<DriveTreeCache>,
    pub note_cache: HashMap<String, (String, zeroize::Zeroizing<String>)>,
}

impl Session {
    pub fn fresh(path: PathBuf, creds: Credentials, vault: Vault) -> Self {
        Self {
            disk: crate::boxes::domain::disk::Disk::new(&path),
            path,
            key: String::new(),
            creds,
            vault,
            dirty: false,
            immediate: false,
            last_edit: None,
            drafts: HashSet::new(),
            save_failed: false,
            save_pending: false,
            edit_version: 0,
            save_version: 0,
            conflict: false,
            push_at: None,
            remote: None,
            selected: None,
            search: String::new(),
            last_delete: None,
            reveal: HashSet::new(),
            show_new: false,
            show_qr: false,
            editing_entry: None,
            editing_folder: None,
            new_folder: None,
            moving_entry: None,
            tab: Tab::Passwords,
            folder: None,
            collapsed: HashSet::new(),
            view: View::List,
            axis: Axis::Target,
            at: Vec::new(),
            loaded_note: None,
            entries: None,
            drive_cache: None,
            drive_tree: None,
            note_cache: HashMap::new(),
        }
    }

    pub fn seen(&mut self) {
        self.disk = crate::boxes::domain::disk::Disk::new(&self.path);
        self.conflict = false;
        self.save_failed = false;
    }
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.edit_version = self.edit_version.wrapping_add(1);
        self.last_edit = Some(Instant::now());
        self.push_at = Some(Instant::now() + pandora_core::github_sync::PUSH_QUIET);
    }

    pub fn mark_now(&mut self) {
        self.mark_dirty();
        self.immediate = true;
        self.push_at = Some(Instant::now() + std::time::Duration::from_secs(2));
    }

    pub fn commit(&mut self, id: &str) {
        self.drafts.remove(id);
        self.mark_dirty();
    }

    pub fn commit_now(&mut self, id: &str) {
        self.drafts.remove(id);
        self.mark_now();
    }

    pub fn snapshot(&self) -> Vault {
        let mut vault = self.vault.clone();
        for id in &self.drafts {
            vault.remove(id);
        }
        vault
    }

    fn forget(&mut self, id: &str) {
        self.vault.remove(id);
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        if self.editing_entry.as_deref() == Some(id) {
            self.editing_entry = None;
        }
        if self.loaded_note.as_deref() == Some(id) {
            self.loaded_note = None;
        }
        self.reveal.retain(|(record, _)| record != id);
        self.note_cache.remove(id);
        self.edit_version = self.edit_version.wrapping_add(1);
    }

    pub fn discard_draft(&mut self, id: &str) {
        if self.drafts.remove(id) {
            self.forget(id);
        }
    }

    pub fn discard_drafts(&mut self) {
        let ids: Vec<String> = self.drafts.drain().collect();
        for id in ids {
            self.forget(&id);
        }
    }

    pub fn prune_drafts(&mut self) {
        if self.drafts.is_empty() {
            return;
        }
        let selected = if self.tab == Tab::Passwords {
            self.selected.as_deref()
        } else {
            None
        };
        let editing = if self.tab == Tab::Drive {
            self.editing_entry.as_deref()
        } else {
            None
        };
        let stale: Vec<String> = self
            .drafts
            .iter()
            .filter(|id| Some(id.as_str()) != selected && Some(id.as_str()) != editing)
            .cloned()
            .collect();
        for id in stale {
            self.drafts.remove(&id);
            self.forget(&id);
        }
    }

    pub fn shown(&self, id: &str, field: Field) -> bool {
        self.reveal.contains(&(id.to_owned(), field))
    }

    pub fn show(&mut self, id: &str, field: Field, on: bool) {
        let key = (id.to_owned(), field);
        if on {
            self.reveal.insert(key);
        } else {
            self.reveal.remove(&key);
        }
    }

    pub fn is_folder(&self, id: &str) -> bool {
        self.vault.folders.iter().any(|f| f.id == id)
    }

    pub fn login_index(&self, id: &str) -> Option<usize> {
        if let Some(index) = self
            .entries
            .as_ref()
            .and_then(|cache| cache.index.get(id))
            .copied()
            && self
                .vault
                .logins
                .get(index)
                .is_some_and(|login| login.id == id)
        {
            return Some(index);
        }
        self.vault.logins.iter().position(|login| login.id == id)
    }

    pub fn login_mut(&mut self, id: &str) -> Option<&mut pandora_core::vault::model::Login> {
        let index = self.login_index(id)?;
        self.vault.logins.get_mut(index)
    }

    pub fn drive_index(&self, id: &str) -> Option<usize> {
        if let Some(index) = self
            .drive_cache
            .as_ref()
            .and_then(|cache| cache.index.get(id))
            .copied()
            && self
                .vault
                .drive
                .get(index)
                .is_some_and(|entry| entry.id() == id)
        {
            return Some(index);
        }
        self.vault.drive.iter().position(|entry| entry.id() == id)
    }

    pub fn drive_mut(&mut self, id: &str) -> Option<&mut pandora_core::vault::model::Entry> {
        let index = self.drive_index(id)?;
        self.vault.drive.get_mut(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_core::vault::model::{Entry, Login, Note};

    fn session() -> Session {
        let creds = Credentials::rekey("master-pass-123", None).unwrap();
        Session::fresh(
            PathBuf::from("/tmp/pandora-draft-test.pandora"),
            creds,
            Vault::new("Test"),
        )
    }

    #[test]
    fn drafts_are_only_persisted_after_an_edit() {
        let mut s = session();
        let mut login = Login::new(1);
        login.id = "draft-login".to_owned();
        s.vault.logins.push(login);
        s.drafts.insert("draft-login".to_owned());
        s.selected = Some("draft-login".to_owned());
        s.tab = Tab::Passwords;
        s.prune_drafts();
        assert!(s.snapshot().logins.is_empty());
        assert!(!s.dirty);
        s.commit("draft-login");
        assert!(s.dirty);
        assert_eq!(s.snapshot().logins.len(), 1);

        let mut note = Note::new(1);
        note.id = "draft-note".to_owned();
        s.vault.drive.push(Entry::Note(note));
        s.drafts.insert("draft-note".to_owned());
        s.selected = Some("draft-note".to_owned());
        s.editing_entry = Some("draft-note".to_owned());
        s.tab = Tab::Drive;
        s.discard_drafts();
        assert!(s.vault.drive.is_empty());
        assert!(s.editing_entry.is_none());
        assert!(s.snapshot().drive.is_empty());
    }
}
