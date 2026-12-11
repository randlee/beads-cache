//! Front-end verbs over the daemon's one `SharedDb`.
//!
//! [`execute`] is the call a front end makes for `cache schedule *` and
//! `cache sync *`. `cache cron run` and `cache tick` are the route's, because
//! they run the built-in sync job rather than only changing a row.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bd_cache_api::{ApiError, Request};
use bd_cache_model::SyncRow;
use sc_cron::Cron;
use sc_runtime_db_sqlite::SharedDb;
use serde_json::{Value, json};

use super::schedules::{self, ScheduleSet, UsePython};

/// Runs one front-end request on `db` and returns its `data` JSON.
///
/// # Errors
///
/// The schedule verb's [`ApiError`]. A request this module does not run is
/// `BD_CACHE.SCHEDULE_INVALID`.
pub async fn execute(
    db: &SharedDb,
    cron: &Cron<SharedDb>,
    cache_path: &Path,
    request: &Request,
) -> Result<Value, ApiError> {
    match request {
        Request::ScheduleSet(set) => {
            schedules::set(
                db,
                &ScheduleSet {
                    expr: set.cron().to_owned(),
                    budget_ms: set.budget_ms().map(Duration::from_millis),
                    hook_reserve_ms: set.hook_reserve_ms().map(Duration::from_millis),
                    post_sync: set.post_sync().map(str::to_owned),
                    python: set.python().map(PathBuf::from),
                    env: set.env().to_vec(),
                },
            )
            .await
            .map_err(ApiError::from)?;
            show_json(cron).await
        }
        Request::ScheduleShow(_) => show_json(cron).await,
        Request::ScheduleEnable(_) => {
            schedules::set_enabled(db, true)
                .await
                .map_err(ApiError::from)?;
            show_json(cron).await
        }
        Request::ScheduleDisable(_) => {
            schedules::set_enabled(db, false)
                .await
                .map_err(ApiError::from)?;
            show_json(cron).await
        }
        Request::ScheduleClear(_) => {
            let cleared = schedules::clear(db).await.map_err(ApiError::from)?;
            Ok(json!({ "cleared": cleared }))
        }
        Request::SyncUsePython(set) => {
            schedules::use_python(
                db,
                cache_path,
                &UsePython {
                    interpreter: PathBuf::from(set.python()),
                    module: set.module().to_owned(),
                    timeout: set.timeout_ms().map(Duration::from_millis),
                    env: set.env().to_vec(),
                    cron: set.cron().map(str::to_owned),
                },
            )
            .await
            .map_err(ApiError::from)?;
            show_json(cron).await
        }
        Request::SyncUseBuiltin(_) => {
            schedules::use_builtin(db).await.map_err(ApiError::from)?;
            show_json(cron).await
        }
        _ => Err(ApiError::internal(
            "this request is not a schedule or sync verb",
        )),
    }
}

async fn show_json(cron: &Cron<SharedDb>) -> Result<Value, ApiError> {
    let rows = cron.list().await.map_err(|error| {
        ApiError::from(bd_cache_model::CacheError::store_failed(
            "show schedules",
            super::schedules::cron_failure(error),
        ))
    })?;
    let builtin = rows.iter().find(|row| SyncRow::Builtin.names(&row.name));
    let python = rows.iter().find(|row| SyncRow::Python.names(&row.name));
    let mode = if python.is_some_and(|row| row.enabled) {
        "python"
    } else if builtin.is_some_and(|row| row.enabled) {
        "builtin"
    } else {
        "none"
    };
    let enabled = builtin.is_some_and(|row| row.enabled);
    let timeout_ms = builtin
        .map(|row| u64::try_from(row.job.timeout.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0);
    let flags: Vec<&str> = if builtin.is_some() && !rows.iter().any(|row| row.enabled) {
        vec!["both_disabled"]
    } else {
        Vec::new()
    };
    Ok(json!({
        "mode": mode,
        "enabled": enabled,
        "timeout_ms": timeout_ms,
        "rows": {
            "builtin": row_json(builtin)?,
            "python": row_json(python)?,
        },
        "hook": null,
        "lease": null,
        "scopes": [],
        "flags": flags,
    }))
}

fn row_json(row: Option<&sc_cron::Schedule>) -> Result<Value, ApiError> {
    let Some(row) = row else {
        return Ok(Value::Null);
    };
    let failed = row.last_error.is_some();
    let outcome = if let Some(error) = &row.last_error {
        Value::String(error.to_string())
    } else if row.last_run_at.is_some() {
        Value::String("ok".to_owned())
    } else {
        Value::Null
    };
    Ok(json!({
        "name": row.name,
        "enabled": row.enabled,
        "budget_ms": row.job.spec.get("budget_ms").cloned().unwrap_or(Value::Null),
        "expr": row.cron.as_str(),
        "next_run_at": row.next_due_at.to_rfc3339(),
        "last_run_at": row.last_run_at.as_ref().map(chrono_stamp),
        "outcome": outcome,
        "consecutive_failures": if failed { 1 } else { 0 },
    }))
}

fn chrono_stamp(time: &sc_cron::Timestamp) -> String {
    time.to_rfc3339()
}
