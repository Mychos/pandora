use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
const KEEP: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Origin {
    pub uri: String,
    pub stamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

impl Recent {
    pub fn at(path: PathBuf) -> Self {
        Self { path, origin: None }
    }
    pub fn label(&self) -> String {
        self.path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "box".to_owned())
    }
}

#[derive(Default, Serialize, Deserialize)]
struct List {
    #[serde(default)]
    entries: Vec<Recent>,
}

fn dir() -> PathBuf {
    pandora_core::vault::store::data_dir()
}
fn file(dir: &Path) -> PathBuf {
    dir.join("recent.json")
}

pub fn load() -> Vec<Recent> {
    read(&dir())
}
pub fn remember(path: &Path, origin: Option<Origin>) -> Vec<Recent> {
    push(&dir(), path, origin);
    read(&dir())
}

/// Drop a box from the recent list; the box file itself is untouched.
pub fn forget(path: &Path) -> Vec<Recent> {
    let dir = dir();
    let mut entries = read(&dir);
    let before = entries.len();
    entries.retain(|entry| entry.path != path);
    if entries.len() != before {
        write(&dir, &entries);
    }
    entries
}

fn read(dir: &Path) -> Vec<Recent> {
    let Ok(bytes) = fs::read(file(dir)) else {
        return Vec::new();
    };
    let list: List = serde_json::from_slice(&bytes).unwrap_or_default();
    list.entries
        .into_iter()
        .filter(|e| e.path.exists())
        .collect()
}

fn push(dir: &Path, path: &Path, origin: Option<Origin>) {
    let mut entries = read(dir);
    let before = entries
        .iter()
        .find(|e| e.path == path)
        .and_then(|e| e.origin.clone());
    entries.retain(|e| e.path != path);
    entries.insert(
        0,
        Recent {
            path: path.to_path_buf(),
            origin: origin.or(before),
        },
    );
    entries.truncate(KEEP);
    write(dir, &entries);
}

fn write(dir: &Path, entries: &[Recent]) {
    let Ok(bytes) = serde_json::to_vec(&List {
        entries: entries.to_vec(),
    }) else {
        return;
    };
    if fs::create_dir_all(dir).is_ok() {
        let _ = pandora_core::vault::store::write_private(&file(dir), &bytes);
    }
}
