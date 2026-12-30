use super::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
pub fn now() -> u64 {
    pandora_core::vault::model::now_secs()
}

pub fn box_key(path: &str) -> String {
    let path = Path::new(path);
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    pandora_core::vault::crypto::digest(canonical.to_string_lossy().as_bytes())
}

pub fn box_key_local(path: &str) -> String {
    let path = Path::new(path);
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    };
    pandora_core::vault::crypto::digest(absolute.to_string_lossy().as_bytes())
}

fn adopt_key(key: &str) -> String {
    if key.contains('/') || key.contains('\\') {
        box_key_local(key)
    } else {
        key.to_owned()
    }
}
fn dir() -> PathBuf {
    pandora_core::vault::store::data_dir()
}
fn file(dir: &Path) -> PathBuf {
    dir.join("prefs.json")
}

pub fn load() -> Prefs {
    flush();
    read(&dir())
}

enum SaveRequest {
    Save(Box<Prefs>),
    Flush(std::sync::mpsc::Sender<()>),
}

fn sender() -> &'static std::sync::mpsc::Sender<SaveRequest> {
    static WORKER: std::sync::OnceLock<std::sync::mpsc::Sender<SaveRequest>> =
        std::sync::OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<SaveRequest>();
        let _ = std::thread::Builder::new()
            .name("pandora-prefs".into())
            .spawn(move || {
                while let Ok(request) = rx.recv() {
                    match request {
                        SaveRequest::Save(prefs) => write(&dir(), &prefs),
                        SaveRequest::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            });
        tx
    })
}

pub fn save_async(prefs: &Prefs) {
    let _ = sender().send(SaveRequest::Save(Box::new(prefs.clone())));
}

fn flush() {
    let (tx, rx) = std::sync::mpsc::channel();
    if sender().send(SaveRequest::Flush(tx)).is_ok() {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(1));
    }
}

fn read(dir: &Path) -> Prefs {
    let Ok(bytes) = fs::read(file(dir)) else {
        return Prefs::default();
    };
    let Ok(mut prefs) = serde_json::from_slice::<Prefs>(&bytes) else {
        let _ = fs::rename(file(dir), file(dir).with_extension("bad"));
        return Prefs::default();
    };
    if prefs.lock_after == LEGACY_LOCK_AFTER {
        prefs.lock_after = DEFAULT_LOCK_AFTER;
    }
    prefs.retry_delay = prefs.retry_delay.min(MAX_RETRY_DELAY);
    prefs.clip_clear = prefs.clip_clear.min(MAX_CLIP_CLEAR);
    if prefs.max_attempts > 0 {
        prefs.retry_delay = prefs.retry_delay.max(MIN_RETRY);
    }
    let mut moved = false;
    fn rekey<T>(keys: HashMap<String, T>, moved: &mut bool) -> HashMap<String, T> {
        keys.into_iter()
            .map(|(k, v)| {
                let key = adopt_key(&k);
                *moved |= key != k;
                (key, v)
            })
            .collect()
    }
    prefs.tries = rekey(std::mem::take(&mut prefs.tries), &mut moved);
    prefs.remotes = rekey(std::mem::take(&mut prefs.remotes), &mut moved);
    if moved {
        write(dir, &prefs);
    }
    prefs
}

fn write(dir: &Path, prefs: &Prefs) {
    let Ok(bytes) = serde_json::to_vec(prefs) else {
        return;
    };
    if fs::create_dir_all(dir).is_ok() {
        let _ = pandora_core::vault::store::write_private(&file(dir), &bytes);
    }
}
