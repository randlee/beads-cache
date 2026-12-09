//! The Python sync row's spawn, adapted onto the daemon's process supervisor.
//!
//! `cache-python` calls [`run`]. The interpreter and module come from the
//! payload [`super::payload::SyncPayload::decode`] already accepted.

use std::ffi::OsString;
use std::process::ExitStatus;
use std::time::Duration;

use bd_cache_model::CacheError;

use super::payload::PythonPayload;
use super::process::{ChildEnv, ChildSpec, TempCwd, supervise};

/// Spawns `interpreter -m module` and waits up to `timeout`.
///
/// `Ok(None)` is an actual kill at the deadline. A wait or read failure is
/// `BD_CACHE.STORE_FAILED` and keeps the source.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the child cannot be spawned, read, or waited.
pub async fn run(
    payload: &PythonPayload,
    timeout: Duration,
) -> Result<Option<ExitStatus>, CacheError> {
    let cwd = TempCwd::new().map_err(|error| {
        CacheError::store_failed("create the python sync working directory", error)
    })?;
    let spec = ChildSpec {
        program: payload.interpreter().path(),
        args: vec![
            OsString::from("-m"),
            OsString::from(payload.interpreter().module()),
        ],
        cwd: cwd.path(),
        input: b"{}",
        env: ChildEnv::Inherit,
    };
    let captured = supervise(&spec, 8 * 1024, tokio::time::sleep(timeout))
        .await
        .map_err(|error| CacheError::store_failed("run the python sync row", error))?;
    Ok(captured.status)
}
