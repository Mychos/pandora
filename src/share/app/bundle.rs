use std::path::PathBuf;

use pandora_core::shared::utils::import;

pub fn bundle_for(
    vault: &pandora_core::vault::model::Vault,
    id: &str,
) -> Result<import::Bundle, String> {
    use pandora_core::vault::model::{Any, Entry};
    let mut bundle = import::Bundle::default();
    match vault.any(id) {
        Some(Any::Login(it)) => bundle.logins.push(it.clone()),
        Some(Any::Otp(it)) => bundle.otps.push(it.clone()),
        Some(Any::Drive(Entry::Note(it))) => {
            let mut note = it.clone();
            note.body = vault.note_text(it)?;
            note.record = None;
            note.loaded = true;
            bundle.notes.push((String::new(), note));
        }
        Some(Any::Drive(Entry::File(_))) => {
            return Err(
                "A document is not sealed in a share — save it out and send it yourself".to_owned(),
            );
        }
        Some(Any::Passkey(_)) => {
            return Err("A passkey cannot be shared: it answers for this box alone".to_owned());
        }
        None => return Err("No such record".to_owned()),
    }
    Ok(bundle)
}

pub(super) fn download_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(pandora_core::vault::store::data_dir)
}
