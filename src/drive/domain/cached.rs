use super::*;
use pandora_core::vault::model::File;
#[derive(Clone)]
pub struct CachedPreview {
    pub key: (usize, u64),
    pub data: Preview,
}

pub fn preview_key(file: &File) -> (usize, u64) {
    (file.bytes(), file.modified)
}
