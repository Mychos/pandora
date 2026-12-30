//! The on-disk contract of a box: header, commit slots, chunked records, manifest.

/// The first bytes of a box. The version is in the marker, so a reader can refuse a
/// newer box before it parses anything.
pub(crate) const MAGIC_V4: &[u8] = b"PANDORA4\n";
pub(crate) const MAGIC_V5: &[u8] = b"PANDORA5\n";
pub(crate) const MAGIC_V6: &[u8] = b"PANDORA6\n";
pub(crate) const MAGIC_V7: &[u8] = b"PANDORA7\n";

/// Fixed so the header can be read and patched without knowing the manifest's size.
/// This is the v4-v6 block; v7 moved to a larger header that holds every access slot.
pub(crate) const HEADER_BLOCK: usize = 4096;
/// A version 6 box keeps two alternating commit slots after its immutable header.
pub(crate) const COMMIT_BLOCK: usize = 4096;
pub(crate) const COMMIT_SLOTS: usize = 2;
/// A version 7 header carries up to 16 access slots, so its block is larger.
pub(crate) const V7_HEADER_BLOCK: usize = 16 * 1024;
/// Where the append-only data area starts in a version 7 box.
pub(crate) const V7_DATA_START: usize = V7_HEADER_BLOCK + COMMIT_BLOCK * COMMIT_SLOTS;

/// Chunk and manifest sizes are rounded to this block; the box is never smaller
/// than the floor.
pub(crate) const PAD_BLOCK: usize = 4096;
pub(crate) const PAD_FLOOR: usize = 64 * 1024;
/// 1 MiB keeps random reads cheap without an enormous manifest index.
pub(crate) const CHUNK: usize = 1024 * 1024;

/// Part of the chunk AAD: a note chunk cannot pass as a file chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Note,
}

impl Kind {
    fn tag(self) -> u8 {
        match self {
            Kind::File => 1,
            Kind::Note => 2,
        }
    }
}

/// AAD for one chunk: id, kind, index, count and length bind it to its record and
/// position.
pub(crate) fn chunk_aad(
    box_id: &str,
    kind: Kind,
    id: &str,
    index: u32,
    count: u32,
    plain_len: u64,
) -> Vec<u8> {
    format!(
        "pandora4-chunk|{box_id}|{}|{id}|{index}|{count}|{plain_len}",
        kind.tag()
    )
    .into_bytes()
}
