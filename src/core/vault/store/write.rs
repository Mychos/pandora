//! The chunked writer: every record is staged first, so a failed save rolls back.

use super::atomic::{parent_of, private_file, snapshot, stash_path, sync_dir};
use super::header::{
    aad, commit_block, header_block, read_layout, Commit, Header, KdfHeader, Layout,
};
use super::{Credentials, CURRENT_VERSION, EXT};
use crate::vault::codec;
use crate::vault::container::{self, Kind, CHUNK, COMMIT_BLOCK, V7_DATA_START, V7_HEADER_BLOCK};
pub(super) use crate::vault::container::{PAD_BLOCK, PAD_FLOOR};
use crate::vault::crypto::{self, Key};
use crate::vault::model::{BlobRecord, ChunkRef, Deleted, Entry, File, Note, PendingFile, Vault};
use crate::vault::reader::BoxReader;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;
use zeroize::Zeroizing;

const COMPACT_FLOOR: u64 = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reuse {
    /// Existing ciphertext stays where it is (append-only save).
    Keep,
    /// Same key, full rewrite: copy the ciphertext to the new file.
    Copy,
    /// Different key: decrypt and re-encrypt the record.
    Reencrypt,
}

struct StagedFile {
    id: String,
    old_record: Option<BlobRecord>,
    data: Zeroizing<Vec<u8>>,
    pending: Option<PendingFile>,
}

struct StagedNote {
    id: String,
    old_record: Option<BlobRecord>,
    body: Zeroizing<String>,
    loaded: bool,
}

fn chunk_count(size: u64) -> Result<u32, String> {
    if size == 0 {
        return Ok(0);
    }
    let count = size.div_ceil(CHUNK as u64);
    u32::try_from(count).map_err(|_| "File has too many chunks".to_owned())
}

#[allow(clippy::too_many_arguments)]
fn write_chunk(
    out: &mut fs::File,
    plain: &mut Vec<u8>,
    original: usize,
    kind: Kind,
    id: &str,
    box_id: &str,
    key: &Key,
    index: u32,
    count: u32,
) -> Result<ChunkRef, String> {
    let padded = if original == 0 {
        0
    } else {
        original.div_ceil(PAD_BLOCK) * PAD_BLOCK
    };
    plain.resize(padded, 0);
    let aad = container::chunk_aad(box_id, kind, id, index, count, original as u64);
    let offset = out
        .stream_position()
        .map_err(|e| format!("Cannot write box: {e}"))?;
    let nonce = crypto::encrypt_in_place(plain, key, &aad)?;
    out.write_all(plain)
        .map_err(|e| format!("Cannot write box: {e}"))?;
    Ok(ChunkRef {
        offset,
        len: plain.len() as u64,
        nonce: codec::encode(&nonce),
    })
}

fn write_blob_from_bytes(
    out: &mut fs::File,
    bytes: &[u8],
    kind: Kind,
    id: &str,
    box_id: &str,
    key: &Key,
) -> Result<BlobRecord, String> {
    let size = bytes.len() as u64;
    let count = chunk_count(size)?;
    let digest = crypto::digest(bytes);
    let mut chunks = Vec::with_capacity(count as usize);
    for (index, part) in bytes.chunks(CHUNK).enumerate() {
        let mut plain = part.to_vec();
        chunks.push(write_chunk(
            out,
            &mut plain,
            part.len(),
            kind,
            id,
            box_id,
            key,
            u32::try_from(index).map_err(|_| "Too many chunks")?,
            count,
        )?);
    }
    Ok(BlobRecord {
        size,
        digest,
        chunks,
    })
}

fn write_blob_from_path(
    out: &mut fs::File,
    path: &Path,
    kind: Kind,
    id: &str,
    box_id: &str,
    key: &Key,
) -> Result<BlobRecord, String> {
    let size = fs::metadata(path)
        .map_err(|e| format!("Cannot read {path:?}: {e}"))?
        .len();
    let count = chunk_count(size)?;
    let mut hasher = crypto::Hasher::new();
    let mut input = fs::File::open(path).map_err(|e| format!("Cannot read {path:?}: {e}"))?;
    let mut chunks = Vec::with_capacity(count as usize);
    for index in 0..count {
        let remaining = size - u64::from(index) * CHUNK as u64;
        let len = remaining.min(CHUNK as u64) as usize;
        let mut plain = vec![0u8; len];
        input
            .read_exact(&mut plain)
            .map_err(|e| format!("Cannot read {path:?}: {e}"))?;
        hasher.update(&plain);
        chunks.push(write_chunk(
            out, &mut plain, len, kind, id, box_id, key, index, count,
        )?);
    }
    Ok(BlobRecord {
        size,
        digest: hasher.finish(),
        chunks,
    })
}

fn copy_record(
    out: &mut fs::File,
    old_path: &Path,
    record: &BlobRecord,
) -> Result<BlobRecord, String> {
    let mut input = fs::File::open(old_path).map_err(|e| format!("Cannot read old box: {e}"))?;
    let mut chunks = Vec::with_capacity(record.chunks.len());
    let mut buffer = vec![0u8; 64 * 1024];
    for chunk in &record.chunks {
        let offset = out
            .stream_position()
            .map_err(|e| format!("Cannot write box: {e}"))?;
        input
            .seek(SeekFrom::Start(chunk.offset))
            .map_err(|e| format!("Cannot seek old box: {e}"))?;
        let mut left = chunk.len;
        while left > 0 {
            let take = left.min(buffer.len() as u64) as usize;
            input
                .read_exact(&mut buffer[..take])
                .map_err(|e| format!("Cannot read old box: {e}"))?;
            out.write_all(&buffer[..take])
                .map_err(|e| format!("Cannot write box: {e}"))?;
            left -= take as u64;
        }
        chunks.push(ChunkRef {
            offset,
            len: chunk.len,
            nonce: chunk.nonce.clone(),
        });
    }
    Ok(BlobRecord {
        size: record.size,
        digest: record.digest.clone(),
        chunks,
    })
}

#[allow(clippy::too_many_arguments)]
fn reencrypt_record(
    out: &mut fs::File,
    reader: &BoxReader,
    record: &BlobRecord,
    kind: Kind,
    id: &str,
    box_id: &str,
    key: &Key,
) -> Result<BlobRecord, String> {
    let count = u32::try_from(record.chunks.len()).map_err(|_| "Too many chunks")?;
    let mut chunks = Vec::with_capacity(record.chunks.len());
    for index in 0..record.chunks.len() {
        let mut plain = reader.read_chunk_plain(kind, id, record, index)?;
        let original = plain.len();
        chunks.push(write_chunk(
            out,
            &mut plain,
            original,
            kind,
            id,
            box_id,
            key,
            u32::try_from(index).map_err(|_| "Too many chunks")?,
            count,
        )?);
    }
    Ok(BlobRecord {
        size: record.size,
        digest: record.digest.clone(),
        chunks,
    })
}

#[allow(clippy::too_many_arguments)]
fn stage_file(
    file: &mut File,
    out: &mut fs::File,
    old_path: &Path,
    old_reader: Option<&BoxReader>,
    reuse: Reuse,
    box_id: &str,
    key: &Key,
    staged: &mut Vec<StagedFile>,
) -> Result<(), String> {
    let id = file.id.clone();
    staged.push(StagedFile {
        id: id.clone(),
        old_record: file.record.clone(),
        data: std::mem::take(&mut file.data),
        pending: file.pending.take(),
    });
    // Rollback state is staged before anything can fail, so a full disk leaves memory untouched.
    let entry = staged.last().expect("Just staged");
    let new_record = if !entry.data.is_empty() {
        write_blob_from_bytes(out, &entry.data, Kind::File, &id, box_id, key)?
    } else if let Some(pending) = &entry.pending {
        write_blob_from_path(out, &pending.path, Kind::File, &id, box_id, key)?
    } else if let Some(record) = &entry.old_record {
        match reuse {
            Reuse::Keep => record.clone(),
            Reuse::Copy => copy_record(out, old_path, record)?,
            Reuse::Reencrypt => {
                let reader = old_reader
                    .ok_or_else(|| "The old box is not open to re-encrypt it".to_owned())?;
                reencrypt_record(out, reader, record, Kind::File, &id, box_id, key)?
            }
        }
    } else {
        write_blob_from_bytes(out, &[], Kind::File, &id, box_id, key)?
    };
    file.record = Some(new_record);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn stage_note(
    note: &mut Note,
    out: &mut fs::File,
    old_path: &Path,
    old_reader: Option<&BoxReader>,
    reuse: Reuse,
    box_id: &str,
    key: &Key,
    staged: &mut Vec<StagedNote>,
) -> Result<(), String> {
    let id = note.id.clone();
    staged.push(StagedNote {
        id: id.clone(),
        old_record: note.record.clone(),
        body: std::mem::take(&mut note.body),
        loaded: note.loaded,
    });
    // As with a file, the staging row exists before the write can fail.
    let entry = staged.last().expect("Just staged");
    let new_record = if let Some(record) = &entry.old_record {
        let unchanged = reuse != Reuse::Reencrypt
            && if entry.loaded {
                crypto::digest(entry.body.as_bytes()) == record.digest
            } else {
                entry.body.is_empty()
            };
        if unchanged {
            match reuse {
                Reuse::Keep => record.clone(),
                Reuse::Copy => copy_record(out, old_path, record)?,
                Reuse::Reencrypt => unreachable!("handled by the unchanged check"),
            }
        } else if entry.loaded || reuse != Reuse::Reencrypt {
            write_blob_from_bytes(out, entry.body.as_bytes(), Kind::Note, &id, box_id, key)?
        } else {
            let reader =
                old_reader.ok_or_else(|| "The old box is not open to re-encrypt it".to_owned())?;
            reencrypt_record(out, reader, record, Kind::Note, &id, box_id, key)?
        }
    } else {
        write_blob_from_bytes(out, entry.body.as_bytes(), Kind::Note, &id, box_id, key)?
    };
    note.record = Some(new_record);
    note.loaded = false;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn stage_entry(
    entry: &mut Entry,
    out: &mut fs::File,
    old_path: &Path,
    old_reader: Option<&BoxReader>,
    reuse: Reuse,
    box_id: &str,
    key: &Key,
    files: &mut Vec<StagedFile>,
    notes: &mut Vec<StagedNote>,
) -> Result<(), String> {
    match entry {
        Entry::File(file) => stage_file(file, out, old_path, old_reader, reuse, box_id, key, files),
        Entry::Note(note) => stage_note(note, out, old_path, old_reader, reuse, box_id, key, notes),
    }
}

fn restore_staged(vault: &mut Vault, files: &mut Vec<StagedFile>, notes: &mut Vec<StagedNote>) {
    for staged in files.drain(..) {
        if let Some(file) = file_mut(vault, &staged.id) {
            file.record = staged.old_record;
            file.data = staged.data;
            file.pending = staged.pending;
        }
    }
    for staged in notes.drain(..) {
        if let Some(note) = note_mut(vault, &staged.id) {
            note.record = staged.old_record;
            note.body = staged.body;
            note.loaded = staged.loaded;
        }
    }
}

fn finish_staged(vault: &mut Vault, files: &mut Vec<StagedFile>, notes: &mut Vec<StagedNote>) {
    for staged in files.drain(..) {
        drop(staged.data);
        if let Some(pending) = staged.pending {
            if pending.owned {
                let _ = fs::remove_file(&pending.path);
            }
        }
    }
    for staged in notes.drain(..) {
        if let Some(note) = note_mut(vault, &staged.id) {
            if staged.loaded {
                note.body = staged.body;
                note.loaded = true;
            } else {
                // A closed note is now chunks; keeping its plaintext body would defeat the point.
                note.body = Zeroizing::new(String::new());
                note.loaded = false;
            }
        }
    }
}

/// Land the temp file on the box. The rename is the whole point — one atomic step, no
/// instant where the file is half written — but a sync client can hold the box open
/// (Drive and OneDrive on Windows refuse a rename over an open handle and allow a
/// delete), so there is one fallback: remove, then move. It is the trade KeePassXC
/// makes for the same folders; the stash holds the version being displaced, so a move
/// that fails after the delete puts that version back instead of leaving the folder
/// without a box.
pub(super) fn finalize(tmp: &Path, path: &Path) -> Result<(), String> {
    let first = match fs::rename(tmp, path) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    if fs::remove_file(path).is_err() {
        return Err(format!("Cannot finalize: {first}"));
    }
    match fs::rename(tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let backup = stash_path(path);
            let _ = super::atomic::copy_private(&backup, path);
            Err(format!("Cannot finalize: {first}; then {e}"))
        }
    }
}

/// Say "now" out loud on the file that just landed.
fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_times(fs::FileTimes::new().set_modified(SystemTime::now()));
    }
}

fn header_of(creds: &Credentials, box_id: &str, offset: u64) -> Header {
    let kdf = creds
        .access
        .iter()
        .find(|slot| slot.is_password())
        .or_else(|| creds.access.first())
        .map(|slot| slot.kdf.clone())
        .unwrap_or(KdfHeader {
            algorithm: "argon2id".to_owned(),
            m_cost: crypto::M_COST,
            t_cost: crypto::T_COST,
            p_cost: crypto::P_COST,
            salt: String::new(),
        });
    Header {
        version: CURRENT_VERSION,
        kdf,
        box_id: box_id.to_owned(),
        key_id: creds.key_id.clone(),
        slots: creds.access.clone(),
        recovery: creds.recovery.clone(),
        manifest_offset: offset,
        manifest_len: 0,
        manifest_nonce: String::new(),
    }
}

fn sealed_manifest(vault: &Vault, header: &mut Header, key: &Key) -> Result<Vec<u8>, String> {
    let mut plain = super::manifest::encode(vault)?;
    let nonce = crypto::encrypt_in_place(&mut plain, key, &aad(header))?;
    header.manifest_len = plain.len() as u64;
    header.manifest_nonce = codec::encode(&nonce);
    Ok(plain)
}

fn pad_to_block(out: &mut fs::File, floor: bool) -> Result<(), String> {
    let end = out
        .stream_position()
        .map_err(|e| format!("Cannot write box: {e}"))?;
    let mut target = end.div_ceil(PAD_BLOCK as u64) * PAD_BLOCK as u64;
    if floor {
        target = target.max(PAD_FLOOR as u64);
    }
    if target > end {
        let zeros = vec![0u8; (target - end) as usize];
        out.write_all(&zeros)
            .map_err(|e| format!("Cannot write box: {e}"))?;
    }
    Ok(())
}

fn chunk_bytes(size: u64) -> u64 {
    if size == 0 {
        return 0;
    }
    let full = size / CHUNK as u64;
    let rem = size % CHUNK as u64;
    let mut total = full * (CHUNK as u64 + 16);
    if rem > 0 {
        let padded = rem.div_ceil(PAD_BLOCK as u64) * PAD_BLOCK as u64;
        total += padded + 16;
    }
    total
}

fn record_bytes(record: &BlobRecord) -> u64 {
    record.chunks.iter().map(|chunk| chunk.len).sum()
}

fn append_base(layout: &Layout) -> u64 {
    let slots = match layout {
        Layout::V6 { slots, .. } | Layout::V7 { slots, .. } => slots,
        Layout::Legacy(_) => return PAD_FLOOR as u64,
    };
    let end = slots
        .iter()
        .flatten()
        .map(|commit| commit.manifest_offset.saturating_add(commit.manifest_len))
        .max()
        .unwrap_or(0);
    end.max(PAD_FLOOR as u64).div_ceil(PAD_BLOCK as u64) * PAD_BLOCK as u64
}

fn estimate_entry(entry: &Entry, live: &mut u64, appended: &mut u64) {
    match entry {
        Entry::File(file) => {
            if !file.data.is_empty() {
                let bytes = chunk_bytes(file.data.len() as u64);
                *live += bytes;
                *appended += bytes;
            } else if let Some(pending) = &file.pending {
                let bytes = chunk_bytes(pending.size);
                *live += bytes;
                *appended += bytes;
            } else if let Some(record) = &file.record {
                *live += record_bytes(record);
            } else {
                *appended += 0;
            }
        }
        Entry::Note(note) => {
            let changed = note.record.is_none()
                || (note.loaded
                    && note.body.len() as u64 != note.record.as_ref().map_or(0, |r| r.size));
            if changed {
                let bytes = chunk_bytes(note.body.len() as u64);
                *live += bytes;
                *appended += bytes;
            } else if let Some(record) = &note.record {
                *live += record_bytes(record);
            }
        }
    }
}

fn needs_compaction(path: &Path, layout: &Layout, vault: &Vault) -> bool {
    let Layout::V7 { slots, active, .. } = layout else {
        return false;
    };
    let Some(active_commit) = slots[*active].as_ref() else {
        return false;
    };
    let mut live_chunks = 0u64;
    let mut appended = 0u64;
    for entry in vault.drive.iter() {
        estimate_entry(entry, &mut live_chunks, &mut appended);
    }
    for trashed in &vault.trash {
        if let Deleted::Drive(entry) = &trashed.record {
            estimate_entry(entry, &mut live_chunks, &mut appended);
        }
    }
    let manifest_est = active_commit.manifest_len.max(PAD_BLOCK as u64);
    appended += manifest_est;
    let base = append_base(layout);
    let final_len = base.saturating_add(appended).div_ceil(PAD_BLOCK as u64) * PAD_BLOCK as u64;
    let new_live = V7_DATA_START as u64 + live_chunks + manifest_est;
    let garbage = final_len.saturating_sub(new_live);
    let _ = path;
    garbage > COMPACT_FLOOR && garbage.saturating_mul(2) >= new_live
}

#[allow(clippy::too_many_arguments)]
fn write_full(
    path: &Path,
    vault: &mut Vault,
    creds: &Credentials,
    box_id: &str,
    generation: u64,
    reuse: Reuse,
    old_path: &Path,
    old_reader: Option<&BoxReader>,
    files: &mut Vec<StagedFile>,
    notes: &mut Vec<StagedNote>,
) -> Result<(), String> {
    let dir = parent_of(path);
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create dir: {e}"))?;
    let tmp = path.with_extension(format!("{EXT}.{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<(), String> {
        let mut out = private_file(&tmp).map_err(|e| format!("Cannot write: {e}"))?;
        out.write_all(&vec![0u8; V7_DATA_START])
            .map_err(|e| format!("Cannot write: {e}"))?;
        for entry in vault.drive.iter_mut() {
            stage_entry(
                entry, &mut out, old_path, old_reader, reuse, box_id, &creds.key, files, notes,
            )?;
        }
        for trashed in vault.trash.iter_mut() {
            let Deleted::Drive(entry) = &mut trashed.record else {
                continue;
            };
            stage_entry(
                entry, &mut out, old_path, old_reader, reuse, box_id, &creds.key, files, notes,
            )?;
        }
        let manifest_offset = out
            .stream_position()
            .map_err(|e| format!("Cannot write: {e}"))?;
        let mut header = header_of(creds, box_id, manifest_offset);
        let manifest = sealed_manifest(vault, &mut header, &creds.key)?;
        out.write_all(&manifest)
            .map_err(|e| format!("Cannot write: {e}"))?;
        pad_to_block(&mut out, true)?;
        out.sync_all().map_err(|e| format!("Fsync: {e}"))?;
        let block = header_block(&header)?;
        out.seek(SeekFrom::Start(0))
            .map_err(|e| format!("Cannot write: {e}"))?;
        out.write_all(&block)
            .map_err(|e| format!("Cannot write: {e}"))?;
        let commit = Commit::new(
            generation,
            manifest_offset,
            header.manifest_len,
            header.manifest_nonce.clone(),
            None,
        );
        let commit = commit_block(&commit)?;
        out.seek(SeekFrom::Start(V7_HEADER_BLOCK as u64))
            .map_err(|e| format!("Cannot write: {e}"))?;
        out.write_all(&commit)
            .map_err(|e| format!("Cannot write: {e}"))?;
        out.sync_all().map_err(|e| format!("Fsync: {e}"))?;
        drop(out);
        snapshot(path);
        finalize(&tmp, path)?;
        touch(path);
        let _ = sync_dir(dir);
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn write_append(
    path: &Path,
    vault: &mut Vault,
    creds: &Credentials,
    layout: &Layout,
    files: &mut Vec<StagedFile>,
    notes: &mut Vec<StagedNote>,
) -> Result<(), String> {
    let Layout::V7 {
        header,
        slots,
        active,
    } = layout
    else {
        return Err("Append save needs a v7 box".to_owned());
    };
    let active_commit = slots[*active]
        .as_ref()
        .ok_or_else(|| "Corrupt box: missing commit".to_owned())?;
    let base = append_base(layout);
    let mut out = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Cannot open box: {e}"))?;
    out.set_len(base)
        .map_err(|e| format!("Cannot write box: {e}"))?;
    out.seek(SeekFrom::Start(base))
        .map_err(|e| format!("Cannot write box: {e}"))?;
    for entry in vault.drive.iter_mut() {
        stage_entry(
            entry,
            &mut out,
            path,
            None,
            Reuse::Keep,
            &header.box_id,
            &creds.key,
            files,
            notes,
        )?;
    }
    for trashed in vault.trash.iter_mut() {
        let Deleted::Drive(entry) = &mut trashed.record else {
            continue;
        };
        stage_entry(
            entry,
            &mut out,
            path,
            None,
            Reuse::Keep,
            &header.box_id,
            &creds.key,
            files,
            notes,
        )?;
    }
    let manifest_offset = out
        .stream_position()
        .map_err(|e| format!("Cannot write box: {e}"))?;
    let mut header_view = header_of(creds, &header.box_id, manifest_offset);
    let manifest = sealed_manifest(vault, &mut header_view, &creds.key)?;
    out.write_all(&manifest)
        .map_err(|e| format!("Cannot write box: {e}"))?;
    pad_to_block(&mut out, false)?;
    out.sync_all().map_err(|e| format!("Fsync: {e}"))?;
    let generation = active_commit
        .generation
        .checked_add(1)
        .ok_or_else(|| "Box generation overflow".to_owned())?;
    let commit = Commit::new(
        generation,
        manifest_offset,
        header_view.manifest_len,
        header_view.manifest_nonce.clone(),
        None,
    );
    let block = commit_block(&commit)?;
    let slot = 1 - *active;
    out.seek(SeekFrom::Start(
        (V7_HEADER_BLOCK + slot * COMMIT_BLOCK) as u64,
    ))
    .map_err(|e| format!("Cannot write box: {e}"))?;
    out.write_all(&block)
        .map_err(|e| format!("Cannot write box: {e}"))?;
    out.sync_all().map_err(|e| format!("Fsync: {e}"))?;
    drop(out);
    let _ = fs::remove_file(stash_path(path));
    touch(path);
    let _ = sync_dir(parent_of(path));
    Ok(())
}

fn write_box(
    path: &Path,
    vault: &mut Vault,
    creds: &Credentials,
    files: &mut Vec<StagedFile>,
    notes: &mut Vec<StagedNote>,
) -> Result<String, String> {
    let layout = read_layout(path)?;
    if layout.is_none() && path.exists() {
        return Err(format!(
            "Not a Pandora box: refusing to overwrite {}",
            path.display()
        ));
    }
    let old_header = layout.as_ref().map(Layout::view);
    let same_key = old_header
        .as_ref()
        .is_some_and(|header| header.version >= 7 && header.key_id == creds.key_id);
    let same_header = same_key
        && old_header.as_ref().is_some_and(|header| {
            header.box_id == creds.box_id
                && header.slots == creds.access
                && header.recovery == creds.recovery
        });
    let box_id = creds.box_id.clone();
    let old_reader = vault.reader.clone();
    let old_path = path.to_path_buf();
    if same_key && same_header {
        if let Some(layout @ Layout::V7 { .. }) = &layout {
            if !needs_compaction(path, layout, vault) {
                write_append(path, vault, creds, layout, files, notes)?;
                return Ok(box_id);
            }
        }
    }
    let reuse = if same_key {
        Reuse::Copy
    } else {
        Reuse::Reencrypt
    };
    let generation = if same_key {
        layout
            .as_ref()
            .map_or(1, |layout| layout.generation().saturating_add(1))
    } else {
        1
    };
    write_full(
        path,
        vault,
        creds,
        &box_id,
        generation,
        reuse,
        &old_path,
        old_reader.as_deref(),
        files,
        notes,
    )?;
    Ok(box_id)
}

fn file_mut<'a>(vault: &'a mut Vault, id: &str) -> Option<&'a mut File> {
    if let Some(file) = vault.drive.iter_mut().find_map(|entry| match entry {
        Entry::File(file) if file.id == id => Some(file),
        _ => None,
    }) {
        return Some(file);
    }
    vault
        .trash
        .iter_mut()
        .find_map(|trashed| match &mut trashed.record {
            Deleted::Drive(Entry::File(file)) if file.id == id => Some(file),
            _ => None,
        })
}

fn note_mut<'a>(vault: &'a mut Vault, id: &str) -> Option<&'a mut Note> {
    if let Some(note) = vault.drive.iter_mut().find_map(|entry| match entry {
        Entry::Note(note) if note.id == id => Some(note),
        _ => None,
    }) {
        return Some(note);
    }
    vault
        .trash
        .iter_mut()
        .find_map(|trashed| match &mut trashed.record {
            Deleted::Drive(Entry::Note(note)) if note.id == id => Some(note),
            _ => None,
        })
}

/// Save bumps the generation and writes the file; staging rolls back on failure.
pub fn save(path: &Path, vault: &mut Vault, creds: &Credentials) -> Result<(), String> {
    crate::vault::store::clear_legacy_stash(path);
    vault.seq = vault.seq.saturating_add(1);
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let result = write_box(path, vault, creds, &mut files, &mut notes);
    match result {
        Ok(box_id) => {
            finish_staged(vault, &mut files, &mut notes);
            vault.reader = Some(Arc::new(BoxReader::new(
                path.to_path_buf(),
                creds.key.clone(),
                box_id,
            )));
            Ok(())
        }
        Err(e) => {
            restore_staged(vault, &mut files, &mut notes);
            Err(e)
        }
    }
}
