//! Schedule verbs on `Cron<SharedDb>` and `NewSchedule`.
//!
//! Five-field input is rejected before any write. The stored names stay
//! `bd-cache.sync.builtin` and `bd-cache.sync.python`.

use std::time::Duration;

use bd_cache_model::{CacheError, ScheduleReason};
use sc_cron::{Cron, CronError, CronExpr, NewSchedule};
use sc_invoke::{Job, JobKind};
use sc_runtime_db_sqlite::SharedDb;
use serde_json::json;

const BUILTIN: &str = "bd-cache.sync.builtin";
const PYTHON: &str = "bd-cache.sync.python";

fn reject_expr(expr: &str) -> Result<(), CacheError> {
    CronExpr::parse(expr).map(|_| ()).map_err(|error| CacheError::ScheduleInvalid {
        detail: format!(
            "{expr} is rejected ({error:?}); the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
        ),
        field: "cron",
        reason: ScheduleReason::OutOfRange,
    })
}

fn job(kind_name: &str) -> Job {
    Job {
        kind: JobKind::new(kind_name).expect("sync job kind"),
        spec: json!({}),
        timeout: Duration::from_secs(25),
    }
}

async fn replace(
    cron: &Cron<SharedDb>,
    name: &str,
    expr: &str,
    kind_name: &str,
    enabled: bool,
) -> Result<(), CacheError> {
    reject_expr(expr)?;
    let existing = cron.list().await.map_err(store_failed)?;
    if let Some(row) = existing.iter().find(|row| row.name == name) {
        cron.remove(&row.id).await.map_err(store_failed)?;
    }
    let id = cron
        .add(NewSchedule {
            name: name.to_owned(),
            cron: expr.to_owned(),
            job: job(kind_name),
            input: json!(null),
        })
        .await
        .map_err(store_failed)?;
    if !enabled {
        cron.set_enabled(&id, false).await.map_err(store_failed)?;
    }
    Ok(())
}

/// `schedule set` for the built-in row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a five-field expression, before any write.
pub async fn set(cron: &Cron<SharedDb>, expr: &str) -> Result<(), CacheError> {
    let rows = cron.list().await.map_err(store_failed)?;
    let enabled = rows
        .iter()
        .find(|row| row.name == BUILTIN)
        .is_none_or(|row| row.enabled);
    replace(cron, BUILTIN, expr, "cache-builtin", enabled).await
}

/// `schedule show`: the stored names and expressions.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the table cannot be read.
pub async fn show(cron: &Cron<SharedDb>) -> Result<Vec<(String, String, bool)>, CacheError> {
    let rows = cron.list().await.map_err(store_failed)?;
    Ok(rows
        .into_iter()
        .filter(|row| row.name == BUILTIN || row.name == PYTHON)
        .map(|row| (row.name, row.cron.as_str().to_owned(), row.enabled))
        .collect())
}

/// `schedule enable` or `schedule disable` for the built-in row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when there is no built-in row, or enable would
/// leave both sync rows enabled.
pub async fn set_enabled(cron: &Cron<SharedDb>, enabled: bool) -> Result<(), CacheError> {
    let rows = cron.list().await.map_err(store_failed)?;
    let Some(builtin) = rows.iter().find(|row| row.name == BUILTIN) else {
        return Err(CacheError::ScheduleInvalid {
            detail: "no built-in sync row".into(),
            field: "schedule",
            reason: ScheduleReason::NoBuiltinRow,
        });
    };
    if enabled && rows.iter().any(|row| row.name == PYTHON && row.enabled) {
        return Err(CacheError::ScheduleInvalid {
            detail: "the Python sync row is enabled".into(),
            field: "schedule",
            reason: ScheduleReason::PythonSyncEnabled,
        });
    }
    cron.set_enabled(&builtin.id, enabled)
        .await
        .map_err(store_failed)
}

/// `schedule clear` removes the built-in row.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the table cannot be updated.
pub async fn clear(cron: &Cron<SharedDb>) -> Result<bool, CacheError> {
    let rows = cron.list().await.map_err(store_failed)?;
    let Some(builtin) = rows.iter().find(|row| row.name == BUILTIN) else {
        return Ok(false);
    };
    cron.remove(&builtin.id).await.map_err(store_failed)?;
    Ok(true)
}

/// `sync use-python`. A five-field `--cron` is rejected before any write.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a rejected expression.
pub async fn use_python(cron: &Cron<SharedDb>, expr: &str) -> Result<(), CacheError> {
    reject_expr(expr)?;
    let rows = cron.list().await.map_err(store_failed)?;
    if let Some(builtin) = rows.iter().find(|row| row.name == BUILTIN && row.enabled) {
        cron.set_enabled(&builtin.id, false)
            .await
            .map_err(store_failed)?;
    }
    replace(cron, PYTHON, expr, "cache-python", true).await
}

/// `sync use-builtin` enables the built-in row and disables the Python row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when the built-in row is absent.
pub async fn use_builtin(cron: &Cron<SharedDb>, expr: &str) -> Result<(), CacheError> {
    reject_expr(expr)?;
    let rows = cron.list().await.map_err(store_failed)?;
    if let Some(python) = rows.iter().find(|row| row.name == PYTHON && row.enabled) {
        cron.set_enabled(&python.id, false)
            .await
            .map_err(store_failed)?;
    }
    replace(cron, BUILTIN, expr, "cache-builtin", true).await
}

fn store_failed(error: CronError) -> CacheError {
    CacheError::StoreFailed {
        detail: format!("{error:?}"),
        source: None,
    }
}
