//! The v7 file: fixed header, chunked records, authenticated manifest. The public
//! side of it — paths, credentials, open and save — is here; the header contract is
//! in `header`, the atomic file writes in `atomic`, and the chunked writer in `write`.

mod access;
mod atomic;
mod header;
mod manifest;
mod write;

#[cfg(test)]
mod tests;

pub use access::{Access, Kind as AccessKind, MAX_SLOTS};
pub use atomic::{
    clear_legacy_stash, forget_stash, prefix_digest, private_sink, stash, stash_path, write_atomic,
    write_private,
};
pub use write::save;

use crate::vault::codec;
use crate::vault::container::{COMMIT_BLOCK, HEADER_BLOCK, V7_HEADER_BLOCK};
use crate::vault::crypto::{self, KdfParams, Key};
use crate::vault::model::Vault;
use crate::vault::Failure;
use atomic::{parent_of, snapshot, sync_dir};
use header::{commit_block, decrypt_manifest, read_header, read_layout, Commit, Header, Layout};
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use zeroize::Zeroizing;

pub const CURRENT_VERSION: u32 = 7;

/// A second factor that answers a challenge: the YubiKey's HMAC-SHA1 response. It is a
/// parameter rather than a call so a test can derive with an answer no hardware gives.
///
/// One open asks it exactly once — the answer is reused for every combination the box
/// could have been written with — so a key that waits for a finger waits once.
pub trait Factor {
    /// The response to one challenge, blocking while the key waits to be touched.
    fn respond(&self, challenge: &[u8]) -> Result<Vec<u8>, String>;
}
pub const EXT: &str = "pandora";

const KEYFILE_MAX: u64 = 8 * 1024 * 1024;

/// The box key plus the access slots needed to rewrap it and write the header.
#[derive(Clone)]
pub struct Credentials {
    pub key: Key,
    pub(super) box_id: String,
    pub(super) key_id: String,
    pub(super) access: Vec<Access>,
    /// A v4-v6 printed recovery slot, kept until a code is made in v7 or the key
    /// rotates. Its wrapped key cannot be resealed without the printed code.
    pub recovery: Option<crate::vault::recovery::Slot>,
    active: Option<String>,
    /// `Some` when the KDF proved whether a keyfile was used; `None` when this
    /// session ran none (biometric or recovery-code unlock). Never in the file.
    keyfile: Option<bool>,
}

fn new_key_id() -> String {
    crypto::digest(&crypto::random_bytes::<16>())
}

impl Credentials {
    pub fn needs_keyfile(&self) -> Option<bool> {
        self.keyfile
    }

    pub fn access(&self) -> &[Access] {
        &self.access
    }

    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn has_recovery(&self) -> bool {
        self.recovery.is_some() || self.access.iter().any(Access::is_recovery)
    }

    pub fn rekey(password: &str, keyfile: Option<&[u8]>) -> Result<Credentials, String> {
        Self::rekey_with(password, keyfile, None)
    }

    /// A whole new box key and one password slot: a fresh box, or a full rekey that
    /// drops every other slot and the recovery code.
    pub fn rekey_with(
        password: &str,
        keyfile: Option<&[u8]>,
        response: Option<&[u8]>,
    ) -> Result<Credentials, String> {
        let key: Key = Zeroizing::new(crypto::random_bytes::<{ crypto::KEY_LEN }>());
        let box_id = codec::encode(&crypto::random_bytes::<16>());
        let secret = crypto::material(password, &secrets(keyfile, response));
        let slot = Access::from_secret(AccessKind::Password, &secret, &key, &box_id)?;
        let active = slot.id.clone();
        Ok(Credentials {
            key,
            box_id,
            key_id: new_key_id(),
            access: vec![slot],
            recovery: None,
            active: Some(active),
            keyfile: Some(keyfile.is_some()),
        })
    }
}

/// Add another password to an unlocked box. No chunk is touched; the next save
/// rewrites the header and manifest under the same key.
pub fn add_password(creds: &mut Credentials, password: &str) -> Result<String, String> {
    let count = creds.access.len() + usize::from(creds.recovery.is_some());
    if count >= MAX_SLOTS {
        return Err(format!("this box already has {MAX_SLOTS} access keys"));
    }
    let secret = crypto::material(password, &[]);
    let slot = Access::from_secret(AccessKind::Password, &secret, &creds.key, &creds.box_id)?;
    let id = slot.id.clone();
    creds.access.push(slot);
    Ok(id)
}

/// Change the password of the active slot and rotate the box key. Every other slot
/// and recovery code is resealed to the new key, so they keep working untouched.
pub fn rotate(
    creds: &Credentials,
    password: &str,
    keyfile: Option<&[u8]>,
    response: Option<&[u8]>,
) -> Result<Credentials, String> {
    let active = creds.active.as_deref().ok_or_else(|| {
        crate::shared::i18n::t("unlock with the password to change it").to_owned()
    })?;
    let index = creds
        .access
        .iter()
        .position(|slot| slot.id == active)
        .ok_or_else(|| {
            crate::shared::i18n::t("unlock with the password to change it").to_owned()
        })?;
    if !creds.access[index].is_password() {
        return Err(crate::shared::i18n::t("unlock with the password to change it").to_owned());
    }
    let key: Key = Zeroizing::new(crypto::random_bytes::<{ crypto::KEY_LEN }>());
    let secret = crypto::material(password, &secrets(keyfile, response));
    let mut access = Vec::with_capacity(creds.access.len());
    for (at, slot) in creds.access.iter().enumerate() {
        if at == index {
            access.push(Access::from_secret_with_id(
                AccessKind::Password,
                slot.id.clone(),
                &secret,
                &key,
                &creds.box_id,
            )?);
        } else {
            let mut other = slot.clone();
            other.reseal(&key, &creds.box_id)?;
            access.push(other);
        }
    }
    Ok(Credentials {
        key,
        box_id: creds.box_id.clone(),
        key_id: new_key_id(),
        access,
        recovery: None,
        active: creds.active.clone(),
        keyfile: Some(keyfile.is_some()),
    })
}

/// Remove one access slot and rotate the box key, re-encrypting every chunk on the
/// next save. The remaining slots and recovery codes are resealed to the new key.
pub fn revoke(creds: &Credentials, slot_id: &str) -> Result<Credentials, String> {
    let index = creds
        .access
        .iter()
        .position(|slot| slot.id == slot_id)
        .ok_or_else(|| crate::shared::i18n::t("that access key is not on this box").to_owned())?;
    if creds.active.as_deref() == Some(slot_id) {
        return Err(crate::shared::i18n::t(
            "that is the password this session uses — change it instead",
        )
        .to_owned());
    }
    let left = creds
        .access
        .iter()
        .enumerate()
        .filter(|(at, slot)| *at != index && slot.is_password())
        .count();
    if left == 0 {
        return Err(crate::shared::i18n::t("a box needs at least one password").to_owned());
    }
    let key: Key = Zeroizing::new(crypto::random_bytes::<{ crypto::KEY_LEN }>());
    let mut access = Vec::with_capacity(creds.access.len() - 1);
    for (at, slot) in creds.access.iter().enumerate() {
        if at == index {
            continue;
        }
        let mut other = slot.clone();
        other.reseal(&key, &creds.box_id)?;
        access.push(other);
    }
    Ok(Credentials {
        key,
        box_id: creds.box_id.clone(),
        key_id: new_key_id(),
        access,
        recovery: None,
        active: creds.active.clone(),
        keyfile: creds.keyfile,
    })
}

/// Where prefs, recents and the default box live. Android has no `dirs`: it hands
/// the app its private directory from `android_main`.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR.get() {
        return dir.clone();
    }
    // The suite saves prefs, recents and working copies through this path in
    // test builds. On the machine's own dir that write lands on the settings and
    // the sources of whoever runs it, so a test build gets a dir of its own —
    // left for the OS to reap rather than removed under a running test.
    #[cfg(test)]
    {
        std::env::temp_dir().join(format!("pandora-tests-{}", std::process::id()))
    }
    #[cfg(not(test))]
    {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("pandora")
    }
}

pub fn default_path() -> PathBuf {
    data_dir().join(format!("vault.{EXT}"))
}

/// A box's name as the name of its file: lowercase, one dash between words, and
/// every letter that carries an accent kept, because a path is UTF-8 and `café`
/// is what the user typed. `None` when nothing survives, so the caller decides
/// what to say instead of a `vault.pandora` appearing behind its back.
pub fn file_name(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    let mut gap = false;
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    (!out.is_empty()).then(|| format!("{out}.{EXT}"))
}

/// Where every working copy lives.
pub fn sources_dir() -> PathBuf {
    data_dir().join("sources")
}

/// The folder name of a working copy, named by a digest of the source: a folder called
/// `sources/github/octocat/boxes` would say which repo somebody mirrors to.
pub fn source_digest(kind: &str, target: &str) -> String {
    crypto::digest(format!("{}|{target}", sanitize(kind)).as_bytes())
}

pub fn source_dir(kind: &str, target: &str) -> PathBuf {
    let dir = sources_dir().join(source_digest(kind, target));
    // The old layout's folder is moved on first look: a copy that never reached the repo
    // is the only copy.
    let legacy = legacy_source_dir(kind, target);
    if !dir.exists() && legacy.is_dir() {
        if let Some(parent) = dir.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::rename(&legacy, &dir);
    }
    dir
}

/// The folder name an older build derived: `sources/<kind>/<owner>/<repo>`.
fn legacy_source_dir(kind: &str, target: &str) -> PathBuf {
    let mut dir = data_dir().join("sources").join(sanitize(kind));
    for segment in target.split('/').filter(|s| !s.is_empty()) {
        dir.push(sanitize(segment));
    }
    dir
}

/// A name that survives a filesystem. A source can be hand-edited, so a `..`
/// segment must never walk out of the boxes dir; an empty name gets a placeholder.
pub(crate) fn sanitize(segment: &str) -> String {
    let cleaned: String = segment
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.') {
        return "_".to_owned();
    }
    cleaned
}

/// Refuses an empty keyfile and one larger than [`KEYFILE_MAX`].
pub fn read_keyfile(path: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let len = fs::metadata(path)
        .map_err(|e| format!("cannot read keyfile: {e}"))?
        .len();
    if len == 0 {
        return Err("keyfile is empty".to_owned());
    }
    if len > KEYFILE_MAX {
        return Err("keyfile is larger than 8 MB".to_owned());
    }
    fs::read(path)
        .map(Zeroizing::new)
        .map_err(|e| format!("cannot read keyfile: {e}"))
}

pub fn create(
    path: &Path,
    name: &str,
    password: &str,
    keyfile: Option<&[u8]>,
) -> Result<(Credentials, Vault), String> {
    let mut vault = Vault::new(name);
    let creds = Credentials::rekey(password, keyfile)?;
    save(path, &mut vault, &creds)?;
    Ok((creds, vault))
}

/// The v7 header of `path`, or an error when the file is missing or not ours.
fn require_header(path: &Path) -> Result<Header, String> {
    match read_header(path)? {
        Some(header) => Ok(header),
        None if path.exists() => Err("not a Pandora box".to_owned()),
        None => Err(format!("cannot read box: {} not found", path.display())),
    }
}

/// Open with the master password. The file does not say whether a keyfile joined
/// the key — that would tell an attacker which way to go — so the KDF tries the
/// keyfile first when handed one, then the password alone, and the AEAD tag decides.
pub fn open(
    path: &Path,
    password: &str,
    keyfile: Option<&[u8]>,
) -> Result<(Credentials, Vault), String> {
    clear_legacy_stash(path);
    open_with(path, password, keyfile, None)
}

/// The box's own id, which its header carries in the clear and every copy keeps.
pub fn box_id(path: &Path) -> Result<String, String> {
    Ok(require_header(path)?.box_id)
}

/// The challenge this box asks its key for: derived from the id the plaintext header
/// carries, so every copy of the file asks the same question and nothing new is
/// written down for the key.
pub fn challenge(path: &Path) -> Result<Vec<u8>, String> {
    let header = require_header(path)?;
    Ok(crate::shared::yubikey::challenge(&header.box_id))
}

/// The same, with a key that answers a challenge. The challenge comes from the box's
/// own id, so nothing has to be stored for it, and a copy of the box asks the same
/// question. The factor is asked once; every combination it can form is then derived
/// until the AEAD tag says which one the box was written with — the box never says.
pub fn open_with(
    path: &Path,
    password: &str,
    keyfile: Option<&[u8]>,
    factor: Option<&dyn Factor>,
) -> Result<(Credentials, Vault), String> {
    clear_legacy_stash(path);
    let header = require_header(path)?;
    // The password first: a box with no key opens without touching one, and a key
    // plugged in for something else costs a frame rather than a touch.
    for (attempt, used_keyfile) in attempts(keyfile, None) {
        if let Some(found) = derive_into(path, &header, password, &attempt, used_keyfile) {
            return Ok(found);
        }
    }
    // Then the key is asked — once — and the combinations it forms are tried.
    let Some(factor) = factor else {
        return Err(Failure::Wrong.to_string());
    };
    let response = factor.respond(&crate::shared::yubikey::challenge(&header.box_id))?;
    for (attempt, used_keyfile) in with_response(keyfile, &response) {
        if let Some(found) = derive_into(path, &header, password, &attempt, used_keyfile) {
            return Ok(found);
        }
    }
    Err(Failure::Wrong.to_string())
}

/// One password attempt against every slot: v7 wraps its box key per slot, while
/// v4-v6 derive the box key straight from the password and are converted to a slot
/// on the way out.
fn derive_into(
    path: &Path,
    header: &Header,
    password: &str,
    attempt: &[&[u8]],
    used_keyfile: bool,
) -> Option<(Credentials, Vault)> {
    let secret = crypto::material(password, attempt);
    if header.version >= 7 {
        for slot in header.slots.iter().filter(|slot| slot.is_password()) {
            let Ok(key) = slot.open(&secret, &header.box_id) else {
                continue;
            };
            let Ok(vault) = decrypt_manifest(path, header, &key) else {
                continue;
            };
            let creds = Credentials {
                key,
                box_id: header.box_id.clone(),
                key_id: header.key_id.clone(),
                access: header.slots.clone(),
                recovery: header.recovery.clone(),
                active: Some(slot.id.clone()),
                keyfile: Some(used_keyfile),
            };
            return Some((creds, vault));
        }
        return None;
    }
    let salt = codec::decode(&header.kdf.salt).ok()?;
    let params = KdfParams {
        m_cost: header.kdf.m_cost,
        t_cost: header.kdf.t_cost,
        p_cost: header.kdf.p_cost,
    };
    let key = crypto::derive_key(&secret, &salt, &params).ok()?;
    let vault = decrypt_manifest(path, header, &key).ok()?;
    let creds = migrated(
        header,
        key,
        Some(used_keyfile),
        header.recovery.clone(),
        true,
    )?;
    Some((creds, vault))
}

/// Lift a v4-v6 box: its password KDF becomes a v7 slot whose wrapping key is the
/// box key it already derives, so the same password still opens it.
fn migrated(
    header: &Header,
    key: Key,
    keyfile: Option<bool>,
    recovery: Option<crate::vault::recovery::Slot>,
    active: bool,
) -> Option<Credentials> {
    let slot = Access::from_kek(
        AccessKind::Password,
        header.kdf.clone(),
        &key,
        &key,
        &header.box_id,
    )
    .ok()?;
    let active = active.then(|| slot.id.clone());
    Some(Credentials {
        key,
        box_id: header.box_id.clone(),
        key_id: new_key_id(),
        access: vec![slot],
        recovery,
        active,
        keyfile,
    })
}

/// The material a box may have been written with when it never enrolled a key: the
/// keyfile, then the plain password.
fn attempts<'a>(
    keyfile: Option<&'a [u8]>,
    _response: Option<&'a [u8]>,
) -> Vec<(Vec<&'a [u8]>, bool)> {
    let mut out: Vec<(Vec<&'a [u8]>, bool)> = Vec::with_capacity(2);
    if let Some(keyfile) = keyfile {
        out.push((vec![keyfile], true));
    }
    out.push((Vec::new(), false));
    out
}

/// The material a box enrolled with a key was written with, in the one order the
/// factors are mixed: the keyfile's digest first, then the response.
fn with_response<'a>(keyfile: Option<&'a [u8]>, response: &'a [u8]) -> Vec<(Vec<&'a [u8]>, bool)> {
    let mut out: Vec<(Vec<&'a [u8]>, bool)> = Vec::with_capacity(2);
    if let Some(keyfile) = keyfile {
        out.push((vec![keyfile, response], true));
    }
    out.push((vec![response], false));
    out
}

/// The secret list `crypto::material` takes, in the one order every derivation uses.
fn secrets<'a>(keyfile: Option<&'a [u8]>, response: Option<&'a [u8]>) -> Vec<&'a [u8]> {
    keyfile.into_iter().chain(response).collect()
}

/// Open a box with a printed recovery code instead of the password. The header says
/// whether there is one; a box without a slot says so, and the wrong code is the tag
/// refusing the key it unwrapped.
pub fn open_with_code(path: &Path, code: &str) -> Result<(Credentials, Vault), String> {
    clear_legacy_stash(path);
    let header = require_header(path)?;
    let has_slots = header.slots.iter().any(Access::is_recovery);
    if header.recovery.is_none() && !has_slots {
        return Err(crate::shared::i18n::t("this box has no recovery code").to_owned());
    }
    let secret = crate::vault::recovery::code_bytes(code)?;
    if header.version >= 7 {
        for slot in header.slots.iter().filter(|slot| slot.is_recovery()) {
            let Ok(key) = slot.open(&secret, &header.box_id) else {
                continue;
            };
            let Ok(vault) = decrypt_manifest(path, &header, &key) else {
                continue;
            };
            return Ok((
                Credentials {
                    key,
                    box_id: header.box_id.clone(),
                    key_id: header.key_id.clone(),
                    access: header.slots.clone(),
                    recovery: header.recovery.clone(),
                    active: Some(slot.id.clone()),
                    keyfile: None,
                },
                vault,
            ));
        }
    }
    if let Some(legacy) = &header.recovery {
        if let Ok(key) = crate::vault::recovery::unwrap(legacy, code, &header.box_id) {
            if let Ok(vault) = decrypt_manifest(path, &header, &key) {
                let creds = if header.version >= 7 {
                    Credentials {
                        key,
                        box_id: header.box_id.clone(),
                        key_id: header.key_id.clone(),
                        access: header.slots.clone(),
                        recovery: header.recovery.clone(),
                        active: None,
                        keyfile: None,
                    }
                } else {
                    migrated(&header, key, None, header.recovery.clone(), false)
                        .ok_or_else(|| Failure::Wrong.to_string())?
                };
                return Ok((creds, vault));
            }
        }
    }
    Err(crate::shared::i18n::t("that code does not open this box").to_owned())
}

/// Put a recovery slot on a box: the box key sealed to a fresh recovery keypair
/// whose private half is wrapped under the printed code. Making a new code replaces
/// every older recovery slot.
pub fn set_recovery(creds: &mut Credentials, code: &str, _box_id: &str) -> Result<(), String> {
    let secret = crate::vault::recovery::code_bytes(code)?;
    let others = creds
        .access
        .iter()
        .filter(|slot| !slot.is_recovery())
        .count();
    if others + 1 > MAX_SLOTS {
        return Err(format!("this box already has {MAX_SLOTS} access keys"));
    }
    let slot = Access::from_secret(AccessKind::Recovery, &secret, &creds.key, &creds.box_id)?;
    creds.access.retain(|slot| !slot.is_recovery());
    creds.access.push(slot);
    creds.recovery = None;
    Ok(())
}

/// Open with a key derived earlier, for biometric unlock: no KDF runs, and the
/// AEAD tag is the whole check, so a rotated key simply fails to decrypt.
pub fn open_keyed(path: &Path, key: Key) -> Result<(Credentials, Vault), String> {
    clear_legacy_stash(path);
    let header = require_header(path)?;
    let vault = decrypt_manifest(path, &header, &key)?;
    let creds = if header.version >= 7 {
        Credentials {
            key,
            box_id: header.box_id.clone(),
            key_id: header.key_id.clone(),
            access: header.slots.clone(),
            recovery: header.recovery.clone(),
            active: None,
            keyfile: None,
        }
    } else {
        migrated(&header, key, None, header.recovery.clone(), false)
            .ok_or_else(|| Failure::Wrong.to_string())?
    };
    Ok((creds, vault))
}

/// Reload the vault from disk using an already-derived key (no KDF run).
pub fn load(path: &Path, creds: &Credentials) -> Result<Vault, String> {
    let header = require_header(path)?;
    decrypt_manifest(path, &header, &creds.key)
}

/// Bytes must open with `creds` before replacing the file, so a foreign box or a
/// re-keyed one cannot eat the local copy. `floor` is the generation a repo copy may
/// not go behind; a stash restore passes `None`.
pub fn adopt(
    path: &Path,
    bytes: &[u8],
    creds: &Credentials,
    floor: Option<u64>,
) -> Result<Vault, String> {
    let candidate = path.with_extension(format!("{EXT}.candidate"));
    write_atomic(&candidate, bytes)?;
    let vault = match load(&candidate, creds) {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_file(&candidate);
            return Err(e);
        }
    };
    if floor.is_some_and(|floor| vault.seq < floor) {
        let _ = fs::remove_file(&candidate);
        return Err(Failure::RolledBack.to_string());
    }
    let dir = parent_of(path);
    snapshot(path);
    fs::rename(&candidate, path).map_err(|e| format!("cannot finalize: {e}"))?;
    sync_dir(dir)?;
    // The candidate's reader names a file that no longer exists; reload from the final path.
    load(path, creds)
}

/// Whether the box can go back one step: a full-rewrite stash or two commits.
pub fn has_backup(path: &Path) -> bool {
    if stash_path(path).is_file() {
        return true;
    }
    match read_layout(path) {
        Ok(Some(Layout::V6 { slots, .. } | Layout::V7 { slots, .. })) => {
            slots.iter().flatten().count() >= 2
        }
        _ => false,
    }
}

/// Put the box back one version: the copy a rewrite or adopt stashed beside its
/// data when there is one, else the older commit slot.
pub fn restore(path: &Path, creds: &Credentials) -> Result<Vault, String> {
    let stash = stash_path(path);
    if stash.is_file() {
        let bytes = fs::read(&stash).map_err(|e| format!("Cannot read backup: {e}"))?;
        return adopt(path, &bytes, creds, None);
    }
    if let Ok(Some(layout)) = read_layout(path) {
        let (header_offset, slots, active, recovery) = match &layout {
            Layout::V6 { slots, active, .. } => (HEADER_BLOCK, slots, *active, true),
            Layout::V7 { slots, active, .. } => (V7_HEADER_BLOCK, slots, *active, false),
            Layout::Legacy(_) => {
                return Err("There is no previous version beside this box".to_owned())
            }
        };
        let previous = (0..2).find(|slot| {
            *slot != active
                && slots[*slot]
                    .as_ref()
                    .zip(slots[active].as_ref())
                    .is_some_and(|(prev, now)| prev.generation < now.generation)
        });
        if let Some(index) = previous {
            let prev = slots[index].as_ref().expect("checked above");
            let view = layout.view_of(index).expect("previous commit exists");
            let vault = decrypt_manifest(path, &view, &creds.key)?;
            let next = slots[active]
                .as_ref()
                .expect("active commit")
                .generation
                .checked_add(1)
                .ok_or_else(|| "Box generation overflow".to_owned())?;
            let commit = Commit::new(
                next,
                prev.manifest_offset,
                prev.manifest_len,
                prev.manifest_nonce.clone(),
                if recovery {
                    prev.recovery.clone()
                } else {
                    None
                },
            );
            let block = commit_block(&commit)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(|e| format!("Cannot write box: {e}"))?;
            file.seek(SeekFrom::Start(
                (header_offset + index * COMMIT_BLOCK) as u64,
            ))
            .map_err(|e| format!("Cannot write box: {e}"))?;
            file.write_all(&block)
                .map_err(|e| format!("Cannot write box: {e}"))?;
            file.sync_all().map_err(|e| format!("Fsync: {e}"))?;
            return Ok(vault);
        }
    }
    Err("There is no previous version beside this box".to_owned())
}
