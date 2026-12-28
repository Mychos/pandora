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
    pub creds: Credentials,
    pub vault: Vault,
    pub dirty: bool,
    pub immediate: bool,
    pub last_edit: Option<Instant>,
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
            creds,
            vault,
            dirty: false,
            immediate: false,
            last_edit: None,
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
