//! The plaintext headers of a box: the legacy single-block v4/v5 header and the v6
//! immutable header with two alternating commit slots pointing at the manifest.

use super::manifest;
use crate::vault::codec;
use crate::vault::container::{COMMIT_BLOCK, HEADER_BLOCK, MAGIC, MAGIC_V4, MAGIC_V5, MAGIC_V6};
use crate::vault::crypto::{self, KdfParams, Key};
use crate::vault::model::Vault;
use crate::vault::reader::BoxReader;
use crate::vault::recovery::Slot;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;
use zeroize::Zeroizing;

use super::CURRENT_VERSION;

/// Four times what this app writes. The params sit in the plaintext header and
/// only authenticate after derivation, so an unchecked `m_cost` can allocate gigabytes.
pub(super) const MAX_M_COST: u32 = crypto::M_COST * 4;
pub(super) const MAX_T_COST: u32 = crypto::T_COST * 4;
pub(super) const MAX_P_COST: u32 = crypto::P_COST * 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfHeader {
    pub algorithm: String,
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: String, // base64
}

/// The resolved view of a box header, whatever container version wrote it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct V4Header {
    pub(super) version: u32,
    pub(super) kdf: KdfHeader,
    pub(super) box_id: String,
    pub(super) manifest_offset: u64,
    pub(super) manifest_len: u64,
    pub(super) manifest_nonce: String,
    /// The box key wrapped under a printed recovery code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) recovery: Option<Slot>,
}

/// The immutable part of a v6 header.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct V6Header {
    pub(super) version: u32,
    pub(super) kdf: KdfHeader,
    pub(super) box_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CommitBody {
    generation: u64,
    manifest_offset: u64,
    manifest_len: u64,
    manifest_nonce: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<Slot>,
}

/// One commit slot of a v6 box: where the current manifest lives and how it opens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Commit {
    pub(super) generation: u64,
    pub(super) manifest_offset: u64,
    pub(super) manifest_len: u64,
    pub(super) manifest_nonce: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) recovery: Option<Slot>,
    digest: String,
}

impl Commit {
    pub(super) fn new(
        generation: u64,
        manifest_offset: u64,
        manifest_len: u64,
        manifest_nonce: String,
        recovery: Option<Slot>,
    ) -> Self {
        let body = CommitBody {
            generation,
            manifest_offset,
            manifest_len,
            manifest_nonce,
            recovery,
        };
        let digest = crypto::digest(&serde_json::to_vec(&body).unwrap_or_default());
        Self {
            generation: body.generation,
            manifest_offset: body.manifest_offset,
            manifest_len: body.manifest_len,
            manifest_nonce: body.manifest_nonce,
            recovery: body.recovery,
            digest,
        }
    }

    fn valid(&self) -> bool {
        let body = CommitBody {
            generation: self.generation,
            manifest_offset: self.manifest_offset,
            manifest_len: self.manifest_len,
            manifest_nonce: self.manifest_nonce.clone(),
            recovery: self.recovery.clone(),
        };
        let digest = crypto::digest(&serde_json::to_vec(&body).unwrap_or_default());
        self.digest == digest
    }
}

/// What a header read found.
pub(super) enum Layout {
    Legacy(V4Header),
    V6 {
        header: V6Header,
        slots: [Option<Commit>; 2],
        active: usize,
    },
}

impl Layout {
    pub(super) fn view(&self) -> V4Header {
        match self {
            Layout::Legacy(header) => header.clone(),
            Layout::V6 {
                header,
                slots,
                active,
            } => {
                let commit = slots[*active].as_ref().expect("active commit is valid");
                V4Header {
                    version: header.version,
                    kdf: header.kdf.clone(),
                    box_id: header.box_id.clone(),
                    manifest_offset: commit.manifest_offset,
                    manifest_len: commit.manifest_len,
                    manifest_nonce: commit.manifest_nonce.clone(),
                    recovery: commit.recovery.clone(),
                }
            }
        }
    }

    pub(super) fn generation(&self) -> u64 {
        match self {
            Layout::Legacy(_) => 0,
            Layout::V6 { slots, active, .. } => {
                slots[*active].as_ref().map_or(0, |it| it.generation)
            }
        }
    }
}

pub(super) fn v4_aad(header: &V4Header) -> Vec<u8> {
    // v4 and v5 strings are frozen: a box written by those versions has one in its
    // tag. v6 covers the same fields plus its own version tag.
    if header.version == 4 {
        return format!(
            "pandora4|{}|{}|{}|{}|{}|{}|{}|{}",
            header.version,
            header.kdf.algorithm,
            header.kdf.m_cost,
            header.kdf.t_cost,
            header.kdf.p_cost,
            header.kdf.salt,
            header.box_id,
            header.manifest_offset
        )
        .into_bytes();
    }
    let recovery = match &header.recovery {
        Some(slot) => format!("{}|{}|{}", slot.salt, slot.nonce, slot.wrapped),
        None => "-".to_owned(),
    };
    format!(
        "pandora{version}|{version}|{algorithm}|{m}|{t}|{p}|{salt}|{box}|{offset}|{recovery}",
        version = header.version,
        algorithm = header.kdf.algorithm,
        m = header.kdf.m_cost,
        t = header.kdf.t_cost,
        p = header.kdf.p_cost,
        salt = header.kdf.salt,
        box = header.box_id,
        offset = header.manifest_offset,
        recovery = recovery,
    )
    .into_bytes()
}

fn padded_body(bytes: &[u8], block: usize) -> Result<Vec<u8>, String> {
    if bytes.len() > block {
        return Err("Header too large".to_owned());
    }
    let mut out = vec![b' '; block];
    out[..bytes.len()].copy_from_slice(bytes);
    Ok(out)
}

pub(super) fn header_block(header: &V4Header) -> Result<Vec<u8>, String> {
    if header.version >= 6 {
        let immutable = V6Header {
            version: header.version,
            kdf: header.kdf.clone(),
            box_id: header.box_id.clone(),
        };
        let json = serde_json::to_vec(&immutable).map_err(|e| format!("Serialize header: {e}"))?;
        let body = padded_body(&json, HEADER_BLOCK - MAGIC.len())?;
        let mut block = Vec::with_capacity(HEADER_BLOCK);
        block.extend_from_slice(MAGIC);
        block.extend_from_slice(&body);
        return Ok(block);
    }
    let json = serde_json::to_vec(header).map_err(|e| format!("Serialize header: {e}"))?;
    if MAGIC.len() + json.len() > HEADER_BLOCK {
        return Err("Header too large".to_owned());
    }
    let mut block = vec![b' '; HEADER_BLOCK];
    let magic = if header.version == 4 {
        MAGIC_V4
    } else {
        MAGIC_V5
    };
    block[..magic.len()].copy_from_slice(magic);
    block[magic.len()..magic.len() + json.len()].copy_from_slice(&json);
    Ok(block)
}

pub(super) fn commit_block(commit: &Commit) -> Result<[u8; COMMIT_BLOCK], String> {
    let json = serde_json::to_vec(commit).map_err(|e| format!("Serialize commit: {e}"))?;
    if json.len() > COMMIT_BLOCK {
        return Err("Commit too large".to_owned());
    }
    let mut block = [b' '; COMMIT_BLOCK];
    block[..json.len()].copy_from_slice(&json);
    Ok(block)
}

fn trim_body(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|b| *b != b' ' && *b != 0)
        .map_or(0, |i| i + 1);
    &bytes[..end]
}

fn read_block(file: &mut fs::File, offset: u64) -> Result<Option<Vec<u8>>, String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("Cannot read box: {e}"))?;
    let mut block = vec![0u8; HEADER_BLOCK];
    let mut filled = 0;
    while filled < block.len() {
        match file.read(&mut block[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(e) => return Err(format!("Cannot read box: {e}")),
        }
    }
    if filled == 0 {
        return Ok(None);
    }
    block.truncate(filled);
    Ok(Some(block))
}

fn validate_kdf(k: &KdfHeader) -> Result<(), String> {
    if k.m_cost > MAX_M_COST || k.t_cost > MAX_T_COST || k.p_cost > MAX_P_COST {
        return Err(format!(
            "Box asks for kdf params this app will not run: {} KiB / {} passes / {} lanes",
            k.m_cost, k.t_cost, k.p_cost
        ));
    }
    Ok(())
}

fn parse_commit(block: &[u8]) -> Option<Commit> {
    let commit: Commit = serde_json::from_slice(trim_body(block)).ok()?;
    commit.valid().then_some(commit)
}

/// The full layout of the box, or `None` when the file is absent or not ours.
pub(super) fn read_layout(path: &Path) -> Result<Option<Layout>, String> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Cannot read box: {e}")),
    };
    let Some(block) = read_block(&mut file, 0)? else {
        return Ok(None);
    };
    if block.starts_with(MAGIC_V6) {
        let header: V6Header = serde_json::from_slice(trim_body(&block[MAGIC_V6.len()..]))
            .map_err(|e| format!("Not a Pandora v6 box: {e}"))?;
        if header.version != 6 {
            return Err(format!(
                "Corrupt box: the marker and the header disagree about its version ({})",
                header.version
            ));
        }
        if header.version > CURRENT_VERSION {
            return Err(format!(
                "Box version {} is newer than this app ({CURRENT_VERSION})",
                header.version
            ));
        }
        validate_kdf(&header.kdf)?;
        let mut slots = [None, None];
        for (index, slot) in slots.iter_mut().enumerate() {
            let offset = (HEADER_BLOCK + index * COMMIT_BLOCK) as u64;
            if let Some(block) = read_block(&mut file, offset)? {
                if block.len() >= COMMIT_BLOCK {
                    *slot = parse_commit(&block);
                }
            }
        }
        let active = (0..2)
            .filter(|index| slots[*index].is_some())
            .max_by_key(|index| slots[*index].as_ref().map_or(0, |it| it.generation))
            .ok_or_else(|| "Corrupt box: no valid commit record".to_owned())?;
        return Ok(Some(Layout::V6 {
            header,
            slots,
            active,
        }));
    }
    let magic = if block.starts_with(MAGIC_V5) {
        MAGIC_V5
    } else if block.starts_with(MAGIC_V4) {
        MAGIC_V4
    } else {
        return Ok(None);
    };
    let body = &block[magic.len()..];
    let header: V4Header = serde_json::from_slice(trim_body(body))
        .map_err(|e| format!("Not a Pandora v4 box: {e}"))?;
    if header.version != magic_version(magic) {
        return Err(format!(
            "Corrupt box: the marker and the header disagree about its version ({})",
            header.version
        ));
    }
    if header.version > CURRENT_VERSION {
        return Err(format!(
            "Box version {} is newer than this app ({CURRENT_VERSION})",
            header.version
        ));
    }
    validate_kdf(&header.kdf)?;
    Ok(Some(Layout::Legacy(header)))
}

pub(super) fn read_header(path: &Path) -> Result<Option<V4Header>, String> {
    Ok(read_layout(path)?.map(|layout| layout.view()))
}

/// The version a marker belongs to.
fn magic_version(magic: &[u8]) -> u32 {
    if magic == MAGIC_V5 {
        5
    } else {
        4
    }
}

pub(super) fn decrypt_manifest(path: &Path, header: &V4Header, key: &Key) -> Result<Vault, String> {
    let size = fs::metadata(path)
        .map_err(|e| format!("Cannot read box: {e}"))?
        .len();
    let end = header.manifest_offset.saturating_add(header.manifest_len);
    if end > size || header.manifest_len > usize::MAX as u64 {
        return Err("Corrupt box: manifest outside the file".to_owned());
    }
    let mut file = fs::File::open(path).map_err(|e| format!("Cannot open box: {e}"))?;
    file.seek(SeekFrom::Start(header.manifest_offset))
        .map_err(|e| format!("Cannot seek in box: {e}"))?;
    let mut ct = vec![0u8; header.manifest_len as usize];
    file.read_exact(&mut ct)
        .map_err(|e| format!("Cannot read box: {e}"))?;
    let nonce = codec::decode(&header.manifest_nonce)?;
    let plain = Zeroizing::new(crypto::decrypt(&nonce, &ct, key, &v4_aad(header))?);
    let mut vault: Vault = if header.version >= 6 {
        manifest::decode(&plain)?
    } else {
        serde_json::from_slice(&plain).map_err(|e| format!("Corrupt box payload: {e}"))?
    };
    vault.reader = Some(Arc::new(BoxReader::new(
        path.to_path_buf(),
        key.clone(),
        header.box_id.clone(),
    )));
    Ok(vault)
}

pub(super) fn header(params: &KdfParams, salt: &[u8]) -> KdfHeader {
    KdfHeader {
        algorithm: "argon2id".to_owned(),
        m_cost: params.m_cost,
        t_cost: params.t_cost,
        p_cost: params.p_cost,
        salt: codec::encode(salt),
    }
}
