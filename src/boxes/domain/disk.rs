use pandora_core::vault::{
    model::Vault,
    store::{self, Credentials},
};
use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::Duration,
};

pub(crate) const CONFLICT: &str = "Box changed on disk — another device synced?";

enum Seen {
    Pending,
    Ready(Option<String>),
}

// A queued save and the final save on lock share the same baseline. The
// second write must recognize the first one's output as our own.
#[derive(Clone)]
pub(crate) struct Disk(Arc<(Mutex<Seen>, Condvar)>);

impl Disk {
    pub fn new(path: &Path) -> Self {
        let disk = Self(Arc::new((Mutex::new(Seen::Pending), Condvar::new())));
        let worker = disk.clone();
        let path = path.to_path_buf();
        let _ = std::thread::Builder::new()
            .name("pandora-disk-baseline".into())
            .spawn(move || worker.set(store::prefix_digest(&path)));
        disk
    }

    fn set(&self, seen: Option<String>) {
        let (lock, ready) = &*self.0;
        let mut guard = lock.lock().unwrap_or_else(|error| error.into_inner());
        if matches!(*guard, Seen::Pending) {
            *guard = Seen::Ready(seen);
            ready.notify_all();
        }
    }

    fn lock_ready<'a>(
        &self,
        path: &Path,
        lock: &'a Mutex<Seen>,
        ready: &Condvar,
    ) -> MutexGuard<'a, Seen> {
        let mut guard = lock.lock().unwrap_or_else(|error| error.into_inner());
        loop {
            if matches!(*guard, Seen::Ready(_)) {
                return guard;
            }
            let (next, waited) = ready
                .wait_timeout(guard, Duration::from_millis(250))
                .unwrap_or_else(|error| error.into_inner());
            guard = next;
            if waited.timed_out() && matches!(*guard, Seen::Pending) {
                *guard = Seen::Ready(store::prefix_digest(path));
                ready.notify_all();
                return guard;
            }
        }
    }

    pub fn changed(&self, path: &Path) -> bool {
        let (lock, ready) = &*self.0;
        let guard = self.lock_ready(path, lock, ready);
        let Seen::Ready(seen) = &*guard else {
            return false;
        };
        match seen.as_ref() {
            Some(seen) => store::prefix_digest(path).is_some_and(|current| &current != seen),
            None => store::prefix_digest(path).is_some(),
        }
    }

    pub fn save(&self, path: &Path, vault: &mut Vault, creds: &Credentials) -> Result<(), String> {
        let (lock, ready) = &*self.0;
        let mut guard = self.lock_ready(path, lock, ready);
        let Seen::Ready(seen) = &*guard else {
            return Err("Saving is unavailable".into());
        };
        if store::prefix_digest(path).is_some_and(|current| seen.as_ref() != Some(&current)) {
            return Err(CONFLICT.into());
        }
        store::save(path, vault, creds)?;
        *guard = Seen::Ready(store::prefix_digest(path));
        ready.notify_all();
        Ok(())
    }
}
