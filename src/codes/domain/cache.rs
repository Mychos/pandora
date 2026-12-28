use std::path::PathBuf;

use gpui::SharedString;

pub struct CodeRow {
    pub id: SharedString,
    pub name: SharedString,
    pub element_id: SharedString,
    pub number_id: SharedString,
    pub copy_button_id: SharedString,
    pub code: Option<(SharedString, SharedString)>,
    pub left: u64,
    pub period: u64,
}

pub struct CodesCache {
    pub path: PathBuf,
    pub revision: u64,
    pub fingerprint: u64,
    pub second: u64,
    pub rows: Vec<CodeRow>,
}
