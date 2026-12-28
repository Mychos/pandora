use pandora_core::vault::{
    model::Vault,
    store::{self, Credentials},
};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

pub(crate) const CONFLICT: &str = "Box changed on disk — another device synced?";

// A queued save and the final save on lock share the same baseline. The
// second write must recognize the first one's output as our own.
#[derive(Clone)]
pub(crate) struct Disk(Arc<Mutex<Option<String>>>);

impl Disk {
    pub fn new(path: &Path) -> Self {
        Self(Arc::new(Mutex::new(store::prefix_digest(path))))
    }

    pub fn changed(&self, path: &Path) -> bool {
        let Ok(seen) = self.0.lock() else {
            return false;
        };
        match seen.as_ref() {
            Some(seen) => store::prefix_digest(path).is_some_and(|current| &current != seen),
            None => store::prefix_digest(path).is_some(),
        }
    }

    pub fn save(&self, path: &Path, vault: &mut Vault, creds: &Credentials) -> Result<(), String> {
        let mut seen = self.0.lock().map_err(|_| "Saving is unavailable")?;
        if store::prefix_digest(path).is_some_and(|current| seen.as_ref() != Some(&current)) {
            return Err(CONFLICT.into());
        }
        store::save(path, vault, creds)?;
        *seen = store::prefix_digest(path);
        Ok(())
    }
}
