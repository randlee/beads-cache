//! On-demand runs of the daemon's `Cron<SharedDb>`.
//!
//! [`cron_run_once`] triggers each enabled row. [`cron_run_hurried`] starts
//! the scheduler and cancels it at `shutdown`, so an in-flight row is not
//! left running past the caller's deadline.

use std::time::Duration;

use bd_cache_model::CacheError;
use sc_cron::{Cron, CronError};
use sc_runtime_db_sqlite::SharedDb;
use tokio_util::sync::CancellationToken;

fn failed(step: &str, error: CronError) -> CacheError {
    CacheError::store_failed(step, super::schedules::cron_failure(error))
}

/// Triggers every enabled sync row once.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when a row cannot be listed or triggered.
pub async fn cron_run_once(cron: &Cron<SharedDb>) -> Result<(), CacheError> {
    let rows = cron
        .list()
        .await
        .map_err(|error| failed("list schedules", error))?;
    for row in rows.into_iter().filter(|row| row.enabled) {
        cron.trigger(&row.id)
            .await
            .map_err(|error| failed("trigger a due schedule", error))?;
    }
    Ok(())
}

/// Runs the scheduler until `shutdown` elapses, then cancels it.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the scheduler returns an error.
pub async fn cron_run_hurried(cron: &Cron<SharedDb>, shutdown: Duration) -> Result<(), CacheError> {
    let cancel = CancellationToken::new();
    let child = cancel.clone();
    let hurry = async move {
        tokio::time::sleep(shutdown).await;
        child.cancel();
    };
    let run = cron.run(cancel.clone());
    tokio::pin!(hurry);
    tokio::pin!(run);
    tokio::select! {
        result = &mut run => result.map_err(|error| failed("run schedules", error))?,
        () = &mut hurry => {
            cancel.cancel();
            run.await.map_err(|error| failed("run schedules", error))?;
        }
    }
    Ok(())
}
