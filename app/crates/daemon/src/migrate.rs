//! Explicit move of v2 `sc_cron_schedule` rows onto `sc_cron_schedules`.
//!
//! Ordinary open does not call this. A five-field expression fails before the
//! database is opened for write, so the file is unchanged.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use bd_cache_model::{CacheError, ScheduleReason};
use rusqlite::OpenFlags;
use sc_cron::{CronExpr, Schedule, ScheduleId};
use sc_invoke::{Job, JobKind};
use store_sqlite::{LegacyScheduleRow, SqliteStore};

const BUILTIN_ROW: &str = "bd-cache.sync.builtin";
const PYTHON_ROW: &str = "bd-cache.sync.python";
const LEGACY_VERSION: &str = "2";

struct LegacyRow {
    name: String,
    expr: String,
    timeout_ms: i64,
    payload: String,
    enabled: bool,
}

/// Moves the legacy rows onto `sc_cron_schedules` and drops the old table.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when an expression is rejected, including a
/// five-field expression. That failure changes nothing. `BD_CACHE.SCHEMA_VERSION`
/// when `user_version` is a nonzero value other than 3.
pub fn migrate_schedules(path: &Path) -> Result<(), CacheError> {
    let rows = read_legacy(path)?;
    let rejected = rejected_expressions(&rows);
    if !rejected.is_empty() {
        return Err(schedule_invalid(path, &rejected));
    }
    let bodies = schedule_bodies(&rows)?;
    SqliteStore::commit_schedule_migration(path, &bodies)
}

/// Replaces one stored expression in `sc_cron_schedule` and does not migrate.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when `expr` is not six fields, seven fields, or
/// an `@macro`. The file is unchanged in that case.
pub fn repair_schedule_expr(path: &Path, name: &str, expr: &str) -> Result<(), CacheError> {
    if let Err(error) = CronExpr::parse(expr) {
        return Err(CacheError::ScheduleInvalid {
            detail: format!(
                "{name}={expr} is rejected ({error:?}); the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
            ),
            field: "cron",
            reason: ScheduleReason::OutOfRange,
        });
    }
    SqliteStore::replace_legacy_expr(path, name, expr)
}

fn read_legacy(path: &Path) -> Result<Vec<LegacyRow>, CacheError> {
    let conn = rusqlite::Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| store_failed(path, error))?;
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| store_failed(path, error))?;
    if version != 0 && version != 3 {
        return Err(CacheError::SchemaVersion {
            detail: format!("{} has schema {version}", path.display()),
        });
    }
    let has_legacy: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map(|count| count > 0)
        .unwrap_or(false);
    if !has_legacy {
        return Err(schedule_invalid(
            path,
            &[(String::from("sc_cron_schedule"), String::from("absent"))],
        ));
    }
    let recorded: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'sc_cron_schedule_version'",
            [],
            |row| row.get(0),
        )
        .ok();
    if recorded.as_deref() != Some(LEGACY_VERSION) {
        return Err(schedule_invalid(
            path,
            &[(
                String::from("sc_cron_schedule_version"),
                recorded.unwrap_or_else(|| String::from("absent")),
            )],
        ));
    }
    let mut statement = conn
        .prepare(
            "SELECT name, expr, timeout_ms, payload, enabled FROM sc_cron_schedule
             WHERE ended_at IS NULL ORDER BY name",
        )
        .map_err(|error| store_failed(path, error))?;
    let rows = statement
        .query_map([], |row| {
            Ok(LegacyRow {
                name: row.get(0)?,
                expr: row.get(1)?,
                timeout_ms: row.get(2)?,
                payload: row.get(3)?,
                enabled: row.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(|error| store_failed(path, error))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| store_failed(path, error))
}

fn rejected_expressions(rows: &[LegacyRow]) -> Vec<(String, String)> {
    rows.iter()
        .filter(|row| CronExpr::parse(&row.expr).is_err())
        .map(|row| (row.name.clone(), row.expr.clone()))
        .collect()
}

fn schedule_bodies(rows: &[LegacyRow]) -> Result<Vec<LegacyScheduleRow>, CacheError> {
    let builtin_on = rows
        .iter()
        .any(|row| row.name == BUILTIN_ROW && row.enabled);
    let python_on = rows.iter().any(|row| row.name == PYTHON_ROW && row.enabled);
    let python_enabled = python_on && !builtin_on;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let timeout = Duration::from_millis(u64::try_from(row.timeout_ms).unwrap_or(0));
        if !(Duration::from_millis(1)..=Duration::from_secs(24 * 60 * 60)).contains(&timeout) {
            return Err(CacheError::ScheduleInvalid {
                detail: format!(
                    "{}={} has timeout_ms {} outside 1..=86400000",
                    row.name, row.expr, row.timeout_ms
                ),
                field: "cron",
                reason: ScheduleReason::OutOfRange,
            });
        }
        let cron = CronExpr::parse(&row.expr).map_err(|error| CacheError::ScheduleInvalid {
            detail: format!("{}={} ({error:?})", row.name, row.expr),
            field: "cron",
            reason: ScheduleReason::OutOfRange,
        })?;
        let enabled = match row.name.as_str() {
            BUILTIN_ROW => row.enabled,
            PYTHON_ROW => python_enabled && row.enabled,
            _ => row.enabled,
        };
        let kind = if row.name == PYTHON_ROW {
            "cache-python"
        } else {
            "cache-builtin"
        };
        let next_due_at = cron::Schedule::from_str(cron.as_str())
            .ok()
            .and_then(|schedule| schedule.after(&chrono::Utc::now()).next())
            .unwrap_or(chrono::DateTime::<chrono::Utc>::MAX_UTC);
        let spec = serde_json::from_str(&row.payload).unwrap_or(serde_json::Value::Null);
        let body = Schedule {
            id: ScheduleId::from(0),
            name: row.name.clone(),
            cron,
            job: Job {
                kind: JobKind::new(kind).expect("job kind"),
                spec,
                timeout,
            },
            input: serde_json::Value::Null,
            enabled,
            next_due_at,
            last_run_at: None,
            last_error: None,
        };
        out.push(LegacyScheduleRow {
            name: row.name.clone(),
            body: serde_json::to_string(&body).map_err(|error| CacheError::StoreFailed {
                detail: error.to_string(),
                source: None,
            })?,
        });
    }
    Ok(out)
}

fn schedule_invalid(path: &Path, rows: &[(String, String)]) -> CacheError {
    let listed = rows
        .iter()
        .map(|(name, expr)| format!("{name}={expr}"))
        .collect::<Vec<_>>()
        .join(", ");
    CacheError::ScheduleInvalid {
        detail: format!(
            "{} still has sc_cron_schedule ({listed}); a rejected expression is not rewritten to six fields",
            path.display()
        ),
        field: "cron",
        reason: ScheduleReason::OutOfRange,
    }
}

fn store_failed(path: &Path, error: impl std::fmt::Display) -> CacheError {
    CacheError::StoreFailed {
        detail: format!("{}: {error}", path.display()),
        source: None,
    }
}
