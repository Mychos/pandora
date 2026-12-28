//! Keeping the GitHub token in the platform's own credential store, so a signed-in
//! run survives a restart. Only the token is stored, never a plain file.

#[cfg(not(target_os = "android"))]
use keyring::Entry;

#[cfg(not(target_os = "android"))]
const SERVICE: &str = "Pandora";

#[cfg(not(target_os = "android"))]
const ACCOUNT: &str = "github";

#[cfg(not(target_os = "android"))]
fn entry() -> Result<Entry, String> {
    Entry::new(SERVICE, ACCOUNT).map_err(|e| {
        crate::shared::i18n::tf("no system credential store: {error}", &[("error", &e)])
    })
}

#[cfg(not(target_os = "android"))]
pub fn load() -> Result<Option<String>, String> {
    match entry()?.get_password() {
        Ok(token) if !token.is_empty() => Ok(Some(token)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(crate::shared::i18n::tf(
            "cannot read the remembered token: {error}",
            &[("error", &e)],
        )),
    }
}

#[cfg(target_os = "android")]
pub fn load() -> Result<Option<String>, String> {
    crate::shared::android::text("recall")
}

#[cfg(not(target_os = "android"))]
pub fn save(token: &str) -> Result<(), String> {
    entry()?.set_password(token).map_err(|e| {
        crate::shared::i18n::tf("cannot remember the token: {error}", &[("error", &e)])
    })
}

#[cfg(target_os = "android")]
pub fn save(token: &str) -> Result<(), String> {
    crate::shared::android::send("keep", token)
}

#[cfg(not(target_os = "android"))]
pub fn forget() -> Result<(), String> {
    let Ok(entry) = entry() else {
        return Ok(());
    };
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(crate::shared::i18n::tf(
            "cannot forget the token: {error}",
            &[("error", &e)],
        )),
    }
}

#[cfg(target_os = "android")]
pub fn forget() -> Result<(), String> {
    crate::shared::android::send_none("drop")
}
