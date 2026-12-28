use zeroize::Zeroizing;

use pandora_core::vault::store::{self};

pub(super) fn read_keyfile(path: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
    if path.trim().is_empty() {
        return Ok(None);
    }
    store::read_keyfile(std::path::Path::new(path.trim())).map(Some)
}
