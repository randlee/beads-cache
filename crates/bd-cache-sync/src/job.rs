//! The files a sync run uses, and the idle wait for the cache mutex.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bd_cache_model::{CacheStore, DrainLock};
use sc_beads::CacheBackend;

use super::run::SharedCache;

/// The files a sync run uses, as the front end opened them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncFiles {
    /// The cache file the process opened.
    pub cache_path: PathBuf,
    /// The beads directory given to the hook and the script, when set.
    pub beads_dir: Option<PathBuf>,
    /// The repository root.
    pub repo_root: PathBuf,
}

/// Waits until no step of a run holds `cache`, or `deadline` passes.
///
/// A poisoned mutex is not held by a live step, so the wait ends. The next
/// command still refuses that cache (`lock_shared`).
#[must_use]
pub fn join_idle<S: CacheStore, L: DrainLock, B: CacheBackend>(
    cache: &SharedCache<S, L, B>,
    deadline: Instant,
) -> bool {
    loop {
        match cache.try_lock() {
            Ok(_) | Err(std::sync::TryLockError::Poisoned(_)) => return true,
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(5)));
    }
}
