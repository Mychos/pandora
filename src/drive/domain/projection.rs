use std::collections::{HashMap, HashSet};

use gpui::SharedString;
#[derive(Clone, Copy)]
pub enum DriveKind {
    Folder,
    Note,
    File(usize),
}

pub struct DriveRow {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: DriveKind,
    pub element_id: SharedString,
}

pub struct DriveCache {
    pub revision: u64,
    pub fingerprint: u64,
    pub query: String,
    pub folder: Option<String>,
    pub rows: Vec<DriveRow>,
    pub kinds: Vec<std::sync::OnceLock<super::FileKind>>,
    pub index: HashMap<String, usize>,
    pub trail: Vec<(SharedString, SharedString)>,
    pub vault_name: SharedString,
}

pub struct DriveTreeRow {
    pub depth: usize,
    pub id: SharedString,
    pub name: SharedString,
    pub kids: bool,
    pub count: usize,
    pub element_id: SharedString,
    pub edit_id: SharedString,
}

pub struct DriveTreeCache {
    pub revision: u64,
    pub fingerprint: u64,
    pub collapsed: HashSet<String>,
    pub rows: Vec<DriveTreeRow>,
    pub all: Vec<DriveTreeRow>,
}

impl DriveCache {
    // Never reads the box on the UI thread; a byte-based kind lands asynchronously.
    pub fn file_kind(
        &self,
        vault: &pandora_core::vault::model::Vault,
        id: &str,
    ) -> super::FileKind {
        let Some(&i) = self.index.get(id) else {
            return super::FileKind::Other;
        };
        if let Some(kind) = self.kinds[i].get() {
            return *kind;
        }
        match vault.drive.get(i) {
            Some(pandora_core::vault::model::Entry::File(file)) => {
                super::file_kind_by_name(&file.name)
            }
            _ => super::FileKind::Other,
        }
    }
}
