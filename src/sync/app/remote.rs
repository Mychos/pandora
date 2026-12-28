use std::fs;
use std::path::Path;

use pandora_core::vault::crypto::digest;
use pandora_core::vault::model::Vault;
use pandora_core::vault::store::{self, Credentials};

use crate::shell::views::state::{FetchedRemote, RemoteKind, RemoteReply};
pub(super) fn open_remote(path: &Path, bytes: &[u8], creds: &Credentials) -> Result<Vault, String> {
    let dir = store::data_dir().join("staging");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create staging folder: {e}"))?;
    let staged = dir.join(format!(
        "{}.pandora",
        digest(path.display().to_string().as_bytes())
    ));
    store::write_private(&staged, bytes)?;
    let opened = store::load(&staged, creds);
    let _ = fs::remove_file(&staged);
    opened
}

pub(super) fn fetch_github(
    path: &Path,
    kind: RemoteKind,
    bytes: &[u8],
    sha: String,
    creds: &Credentials,
) -> Result<RemoteReply, String> {
    match open_remote(path, bytes, creds) {
        Ok(vault) => Ok(RemoteReply::Fetched(Box::new(FetchedRemote {
            path: path.to_owned(),
            kind,
            vault,
            stamp: 0,
            sha,
        }))),
        Err(e) => Ok(RemoteReply::Blocked(
            path.to_owned(),
            format!("The remote copy does not open with this box's key: {e}"),
        )),
    }
}
