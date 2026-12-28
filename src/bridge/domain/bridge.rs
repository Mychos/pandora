use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::*;
use pandora_core::bridge::protocol::{self};
use pandora_core::bridge::socket::{Listener, Stream};
pub struct Bridge {
    _tx: mpsc::Sender<Incoming>,
    pub rx: mpsc::Receiver<Incoming>,
    pub waiting: Vec<Waiting>,
    pub picked: Option<PathBuf>,
    pub remember: bool,
    pub listening: bool,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
    socket: Option<PathBuf>,
}

impl Bridge {
    pub fn start() -> Self {
        Self::start_at(&pandora_core::bridge::socket::path())
    }

    pub fn start_at(path: &Path) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut bridge = Self {
            _tx: tx.clone(),
            rx,
            waiting: Vec::new(),
            picked: None,
            remember: true,
            listening: false,
            stop: Arc::new(AtomicBool::new(false)),
            accept: None,
            socket: None,
        };
        if let Ok(Some(listener)) = Listener::bind_at(path) {
            let tx_accept = tx.clone();
            let stop = Arc::clone(&bridge.stop);
            let inflight = Arc::new(AtomicUsize::new(0));
            if let Ok(handle) = thread::Builder::new()
                .name("pandora-bridge-listen".to_owned())
                .spawn(move || {
                    while !stop.load(Ordering::SeqCst) {
                        while inflight.load(Ordering::Relaxed) >= INFLIGHT {
                            thread::sleep(Duration::from_millis(20));
                        }
                        match listener.accept_timeout(Duration::from_millis(50)) {
                            Ok(Some(stream)) => {
                                inflight.fetch_add(1, Ordering::Relaxed);
                                let tx = tx_accept.clone();
                                let worker_inflight = Arc::clone(&inflight);
                                let spawned = thread::Builder::new()
                                    .name("pandora-bridge".to_owned())
                                    .spawn(move || read_one(stream, tx, worker_inflight));
                                if spawned.is_err() {
                                    inflight.fetch_sub(1, Ordering::Relaxed);
                                }
                            }
                            Ok(None) => {}
                            Err(_) => break,
                        }
                    }
                })
            {
                bridge.accept = Some(handle);
                bridge.listening = true;
                bridge.socket = Some(path.to_path_buf());
            }
        }
        bridge
    }

    pub fn asking(&self) -> Option<&str> {
        self.waiting.first().map(|waiting| waiting.caller.as_str())
    }

    pub fn reply(stream: Stream, id: Option<u64>, response: &protocol::Response) {
        let mut stream = stream;
        let _ = protocol::reply(&mut stream, id, response);
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.accept.take() {
            let _ = handle.join();
        }
        if let Some(path) = self.socket.take() {
            let _ = fs::remove_file(path);
        }
    }
}
