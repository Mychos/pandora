use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use super::*;
use pandora_core::bridge::protocol::{self};
use pandora_core::bridge::socket::Stream;
pub(super) fn read_one(mut stream: Stream, tx: mpsc::Sender<Incoming>, inflight: Arc<AtomicUsize>) {
    let _ = stream.set_read_timeout(Some(READ));
    let (id, caller, request) = match protocol::read(&mut stream) {
        Ok(Some(bytes)) => {
            let envelope = protocol::parse(&bytes);
            (
                envelope.id,
                envelope.caller.unwrap_or_else(|| UNKNOWN.to_owned()),
                envelope.request,
            )
        }
        Ok(None) => (None, UNKNOWN.to_owned(), Err("Nothing was sent".to_owned())),
        Err(e) => (None, UNKNOWN.to_owned(), Err(format!("Unreadable: {e}"))),
    };
    let _ = tx.send(Incoming {
        stream,
        caller,
        id,
        request,
    });
    inflight.fetch_sub(1, Ordering::Relaxed);
}
