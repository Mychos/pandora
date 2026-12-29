//! The version 6 payload: compact CBOR, deflated before it is sealed.

use crate::vault::model::Vault;
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::io::{Read, Write};

const MAX_PLAIN: u64 = 256 * 1024 * 1024;

pub(super) fn encode(vault: &Vault) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    ciborium::into_writer(vault, &mut raw).map_err(|e| format!("Serialize: {e}"))?;
    let mut out = Vec::new();
    let mut encoder = DeflateEncoder::new(&mut out, Compression::new(6));
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Serialize: {e}"))?;
    encoder.finish().map_err(|e| format!("Serialize: {e}"))?;
    Ok(out)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Vault, String> {
    let mut raw = Vec::new();
    DeflateDecoder::new(bytes)
        .take(MAX_PLAIN + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("Corrupt box payload: {e}"))?;
    if raw.len() as u64 > MAX_PLAIN {
        return Err("Corrupt box payload: manifest too large".to_owned());
    }
    ciborium::from_reader(raw.as_slice()).map_err(|e| format!("Corrupt box payload: {e}"))
}
