//! Every file this crate writes: sibling tmp, fsync, rename, fsync dir, mode 0600.

use crate::vault::store::data_dir;
use crate::vault::store::EXT;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The one way this crate writes a box file: sibling tmp, fsync, rename, fsync dir.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = parent_of(path);
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create dir: {e}"))?;

    // A random tmp name: a fixed one can be planted as a symlink and written through.
    let tmp = path.with_extension(format!("{EXT}.{}.tmp", uuid::Uuid::new_v4()));
    let mut f = private_file(&tmp).map_err(|e| format!("Cannot write: {e}"))?;
    f.write_all(bytes)
        .map_err(|e| format!("Cannot write: {e}"))?;
    f.sync_all().map_err(|e| format!("Fsync: {e}"))?;
    drop(f);
    fs::rename(&tmp, path).map_err(|e| format!("Cannot finalize: {e}"))?;
    sync_dir(dir)
}

/// Where the stash of `path` lives: in the data dir, keyed by the box's digest,
/// so the vault's own folder stays clean and the copy never travels with a sync.
/// `backups/` is created on demand.
pub fn stash_path(path: &Path) -> PathBuf {
    data_dir().join("backups").join(format!(
        "{}.{}.bak",
        crate::vault::crypto::digest(path.display().to_string().as_bytes()),
        EXT
    ))
}

/// Keep the version a box is about to lose in one slot, overwritten each
/// time: a copy, not a link, and never a growing history. Lives in the data dir,
/// keyed by the box's digest, so the vault's folder stays clean.
pub fn stash(path: &Path) {
    if !path.is_file() {
        return;
    }
    let backup = stash_path(path);
    if let Some(dir) = backup.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::remove_file(&backup);
    let _ = copy_private(path, &backup);
}

/// Snapshot the version a full rewrite is about to displace. A hard link is free
/// when the filesystem supports it and the box is already private; otherwise copy.
pub(super) fn snapshot(path: &Path) {
    if !path.is_file() {
        return;
    }
    let backup = stash_path(path);
    if let Some(dir) = backup.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::remove_file(&backup);
    if link_private(path, &backup).is_err() {
        let _ = copy_private(path, &backup);
    }
}

#[cfg(unix)]
fn link_private(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    if fs::metadata(from)?.permissions().mode() & 0o077 != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "box is not private",
        ));
    }
    fs::hard_link(from, to)
}

#[cfg(not(unix))]
fn link_private(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::hard_link(from, to)
}

/// `fs::copy` would inherit the box's mode, so a file left at 0644 would leave a
/// world-readable copy of the same secret; 0600 from creation, plus the fsync a stash needs.
pub(super) fn copy_private(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut input = fs::File::open(from)?;
    let mut out = private_file(to)?;
    std::io::copy(&mut input, &mut out)?;
    out.sync_all()
}

/// Drop the stash. A password change owes it: what sits there is sealed with the
/// old key. A deleted box owes it too, since the copy is a version of that box.
pub fn forget_stash(path: &Path) {
    let _ = fs::remove_file(stash_path(path));
}

/// Drop a stash left by an older build beside the vault. Older versions kept
/// `<vault>.pandora.bak` next to the box; the new layout stores it in the data
/// dir, so the stray sidecar is just removed. No backward compatibility is
/// kept: this project is in development.
pub fn clear_legacy_stash(path: &Path) {
    let old = path.with_extension(format!("{EXT}.bak"));
    let _ = fs::remove_file(&old);
}

/// Every other file the app writes — prefs, recents, an export — goes out private too.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = private_file(path).map_err(|e| format!("Cannot write: {e}"))?;
    f.write_all(bytes).map_err(|e| format!("Cannot write: {e}"))
}

/// A private file for a streaming export, 0600 from creation like [`write_private`].
pub fn private_sink(path: &Path) -> Result<fs::File, String> {
    private_file(path).map_err(|e| format!("Cannot write: {e}"))
}

/// Readable and writable by its owner alone, so nobody else reads a box or an export.
#[cfg(unix)]
pub(super) fn private_file(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    let f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // `mode` only bites on creation, so a file an older build left at 0644 is fixed here.
    f.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(f)
}

#[cfg(not(unix))]
pub(super) fn private_file(path: &Path) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
}

pub(super) fn parent_of(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Windows cannot open a directory for sync, so the guarantee is unix-only.
#[cfg(unix)]
pub(super) fn sync_dir(dir: &Path) -> Result<(), String> {
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| format!("Fsync dir: {e}"))
}

#[cfg(not(unix))]
pub(super) fn sync_dir(_dir: &Path) -> Result<(), String> {
    Ok(())
}

/// The header block as it stands on disk: the content fingerprint that says whether
/// this is still the copy a session left. A modification time is what a cloud mount
/// lies about — rclone freezes it for hours and a sync service moves it without the
/// bytes changing — while these bytes carry a fresh nonce on every save, so another
/// writer cannot land on the same one. Cheap: one 4 KiB read, not the whole box.
pub fn prefix_digest(path: &Path) -> Option<String> {
    use crate::vault::container::V7_DATA_START;
    use std::io::Read;

    let mut file = fs::File::open(path).ok()?;
    let mut head = vec![0u8; V7_DATA_START];
    let mut filled = 0;
    while filled < head.len() {
        match file.read(&mut head[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(_) => return None,
        }
    }
    if filled == 0 {
        return None;
    }
    head.truncate(filled);
    Some(crate::vault::crypto::digest(&head))
}
