//! The trust check before any row's or hook's code runs (REQ-BDC-0723, ADR-SYNC-0008).
//!
//! [`TrustedCacheFile`] is a proof value only [`TrustedCacheFile::check`]
//! builds: the cache file is owned by this process's effective user and is
//! neither group- nor world-writable. The post-sync hook runner and the Python
//! row take it by value, so no code runs without a check made for that
//! launch; it is neither `Clone` nor `Copy`, so the `cron.stop` and
//! `cron.tick` launches of one run each make their own.
//!
//! The effective uid comes from `rustix::process::geteuid`, a safe wrapper
//! (QA97R2-014): this crate keeps no `unsafe` call. On Windows the ACL check
//! is a documented gap, and every file passes.

use std::fmt;
use std::path::{Path, PathBuf};

/// Proof that the cache file passed the trust check for one launch.
#[derive(Debug)]
pub struct TrustedCacheFile {
    path: PathBuf,
}

/// Why a cache file failed the trust check.
#[derive(Debug)]
pub enum UntrustedReason {
    /// `metadata` could not be read. The error is [`Error::source`](std::error::Error::source).
    Metadata(std::io::Error),
    /// The file is owned by `owner`, not the current user.
    OtherOwner {
        /// The file's uid.
        owner: u32,
        /// This process's effective uid.
        current: u32,
    },
    /// Group- or world-writable.
    Writable {
        /// The permission bits.
        mode: u32,
    },
}

/// The cache file failed the trust check: no code is run.
#[derive(Debug)]
pub struct Untrusted {
    /// The cache file.
    pub path: PathBuf,
    /// Why no code runs.
    pub reason: UntrustedReason,
}

impl fmt::Display for Untrusted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            UntrustedReason::Metadata(_) => write!(
                f,
                "the cache file {} could not be read; no hook or Python row runs from it",
                self.path.display()
            ),
            UntrustedReason::OtherOwner { owner, current } => write!(
                f,
                "the cache file {} is owned by uid {owner}, not by the current user (uid {current})",
                self.path.display()
            ),
            UntrustedReason::Writable { mode } => write!(
                f,
                "the cache file {} is group- or world-writable (mode {mode:04o})",
                self.path.display()
            ),
        }
    }
}

impl std::error::Error for Untrusted {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.reason {
            UntrustedReason::Metadata(error) => Some(error),
            UntrustedReason::OtherOwner { .. } | UntrustedReason::Writable { .. } => None,
        }
    }
}

impl TrustedCacheFile {
    /// Checks `path`: owned by the effective user, not group- or world-writable (Unix).
    ///
    /// # Errors
    ///
    /// [`Untrusted`] when the file cannot be read, has another owner, or is
    /// group- or world-writable.
    ///
    /// # Examples
    ///
    /// ```
    /// # #[cfg(unix)] {
    /// use std::os::unix::fs::PermissionsExt;
    /// use bd_cache_sync::trust::TrustedCacheFile;
    ///
    /// let file = tempfile::NamedTempFile::new().unwrap();
    /// std::fs::set_permissions(file.path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    /// assert!(TrustedCacheFile::check(file.path()).is_ok());
    /// std::fs::set_permissions(file.path(), std::fs::Permissions::from_mode(0o664)).unwrap();
    /// assert!(TrustedCacheFile::check(file.path()).is_err());
    /// # }
    /// ```
    pub fn check(path: &Path) -> Result<Self, Untrusted> {
        check_platform(path)?;
        Ok(Self {
            path: path.to_path_buf(),
        })
    }

    /// The checked file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(unix)]
fn check_platform(path: &Path) -> Result<(), Untrusted> {
    use std::os::unix::fs::MetadataExt as _;
    let meta = std::fs::metadata(path).map_err(|error| Untrusted {
        path: path.to_path_buf(),
        reason: UntrustedReason::Metadata(error),
    })?;
    let euid = rustix::process::geteuid().as_raw();
    if meta.uid() != euid {
        return Err(Untrusted {
            path: path.to_path_buf(),
            reason: UntrustedReason::OtherOwner {
                owner: meta.uid(),
                current: euid,
            },
        });
    }
    let mode = meta.mode() & 0o7777;
    if mode & 0o022 != 0 {
        return Err(Untrusted {
            path: path.to_path_buf(),
            reason: UntrustedReason::Writable { mode },
        });
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_platform(path: &Path) -> Result<(), Untrusted> {
    // The Windows ACL check is a documented gap (REQ-BDC-0723): the file
    // must exist, and nothing more is checked.
    std::fs::metadata(path)
        .map(|_| ())
        .map_err(|error| Untrusted {
            path: path.to_path_buf(),
            reason: UntrustedReason::Metadata(error),
        })
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    #[test]
    fn a_private_file_is_trusted_and_a_group_or_world_writable_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite3");
        std::fs::write(&path, b"").unwrap();
        for (mode, trusted) in [(0o600, true), (0o644, true), (0o664, false), (0o646, false)] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(TrustedCacheFile::check(&path).is_ok(), trusted, "{mode:o}");
        }
        assert!(TrustedCacheFile::check(&dir.path().join("missing")).is_err());
    }
}
