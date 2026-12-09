//! What `cache health` reads of the sync rows on `Cron<SharedDb>`.
//!
//! [`sync_facts`] lists the rows. [`execute_api`] passes those facts to
//! `bd-cache-api` for `cache health` and runs every other api command itself.

use std::time::Duration;

use bd_cache::Cache;
use bd_cache_api::{
    ApiError, CacheFacts, Data, Request, SyncFacts, SyncRowFacts, SyncRows, execute, execute_health,
};
use bd_cache_model::{CacheError, CacheStore, DrainLock, SyncRow};
use sc_beads::{CacheBackend, Timestamp};
use sc_cron::{Cron, CronError};
use sc_runtime_db_sqlite::SharedDb;

use super::payload::SyncPayload;

fn failed(step: &str, error: CronError) -> CacheError {
    CacheError::store_failed(step, super::schedules::cron_failure(error))
}

fn cache_time(at: &sc_cron::Timestamp) -> Result<Timestamp, CacheError> {
    Timestamp::from_unix(at.timestamp()).map_err(|error| {
        CacheError::store_failed("a schedule time is outside the cache range", error)
    })
}

/// The sync rows `cache health` judges.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the table cannot be listed or a time is out of range.
pub async fn sync_facts(cron: &Cron<SharedDb>) -> Result<SyncFacts, CacheError> {
    let rows = cron
        .list()
        .await
        .map_err(|error| failed("list schedules", error))?;
    let sync: Vec<_> = rows
        .into_iter()
        .filter(|row| {
            row.name == bd_cache_model::BUILTIN_ROW || row.name == bd_cache_model::PYTHON_ROW
        })
        .collect();
    if sync.is_empty() {
        return Ok(SyncFacts {
            rows: SyncRows::NoRows,
            hook_failures: None,
        });
    }
    let Some(enabled) = sync.iter().find(|row| row.enabled) else {
        return Ok(SyncFacts {
            rows: SyncRows::AllDisabled,
            hook_failures: None,
        });
    };
    let kind = if enabled.name == bd_cache_model::PYTHON_ROW {
        SyncRow::Python
    } else {
        SyncRow::Builtin
    };
    let names_hook = sync.iter().any(|row| {
        row.name == bd_cache_model::BUILTIN_ROW
            && matches!(
                SyncPayload::decode(&row.job.spec),
                Ok(SyncPayload::Builtin(payload)) if payload.hook.is_some()
            )
    });
    Ok(SyncFacts {
        rows: SyncRows::Enabled(SyncRowFacts {
            row: kind,
            created_at: cache_time(&enabled.next_due_at)?,
            period: Some(Duration::from_secs(86_400)),
            last_run_at: enabled.last_run_at.as_ref().map(cache_time).transpose()?,
            outcome: enabled
                .last_error
                .as_ref()
                .map(|error| error.message.clone()),
            run_id: None,
            consecutive_failures: u32::from(enabled.last_error.is_some()),
        }),
        hook_failures: if names_hook { Some(0) } else { None },
    })
}

/// `cache health` through [`execute_health`]; every other api command through [`execute`].
///
/// # Errors
///
/// The command's [`ApiError`]. A failure to read the rows is passed to health.
pub async fn execute_api<S, L, B>(
    cron: &Cron<SharedDb>,
    cache: &mut Cache<S, L, B>,
    request: &Request,
    facts: &CacheFacts,
) -> Result<Data, ApiError>
where
    S: CacheStore,
    L: DrainLock,
    B: CacheBackend,
{
    match request {
        Request::CacheHealth(health) => {
            let sync = sync_facts(cron).await;
            execute_health(cache, *health, sync)
        }
        other => Ok(execute(cache, other, facts)?),
    }
}
