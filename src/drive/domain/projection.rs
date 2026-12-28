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
    // Read only visible files, once per projection. Never retain their plaintext.
    pub fn file_kind(
        &self,
        vault: &pandora_core::vault::model::Vault,
        id: &str,
    ) -> super::FileKind {
        let Some(&i) = self.index.get(id) else {
            return super::FileKind::Other;
        };
        *self.kinds[i].get_or_init(|| {
            let pandora_core::vault::model::Entry::File(file) = &vault.drive[i] else {
                return super::FileKind::Other;
            };
            match vault.read_prefix(file, super::TEXT_LIMIT) {
                Ok(bytes) => super::file_kind(&file.name, &bytes),
                Err(_) => super::FileKind::Other,
            }
        })
    }
}
