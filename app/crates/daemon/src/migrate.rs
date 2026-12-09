//! Explicit move of v2 `sc_cron_schedule` rows onto `sc_cron_schedules`.
//!
//! Ordinary open does not call this. A five-field expression fails before a
//! shared database is opened, so the file is unchanged. The commit and a
//! legacy expression replace run on the one handle the caller opened.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use bd_cache_model::{CacheError, ScheduleReason};
use rusqlite::{OpenFlags, OptionalExtension};
use sc_cron::{CronExpr, NewSchedule, Schedule, ScheduleId};
use sc_invoke::{Job, JobKind};
use serde_json::Value;
use store_sqlite::{
    Connection, LegacyScheduleRow, SC_CRON_SCHEDULE_VERSION_KEY, SCHEMA_VERSION, SqliteStore,
};

use crate::sync::payload::SyncPayload;

const BUILTIN_ROW: &str = "bd-cache.sync.builtin";
const PYTHON_ROW: &str = "bd-cache.sync.python";
const LEGACY_VERSION: &str = "2";

struct LegacyRow {
    name: String,
    expr: String,
    timeout_ms: i64,
    payload: String,
    enabled: bool,
    /// Parsed once. Absent when the expression is rejected.
    cron: Option<CronExpr>,
}

/// One expression the migration will not rewrite.
struct RejectedExpr {
    name: String,
    expr: String,
}

/// Moves the legacy rows onto `sc_cron_schedules` and drops the old table.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when the legacy table is missing, its version
/// row is wrong, or an expression is rejected. A rejected expression changes
/// nothing. `BD_CACHE.SCHEMA_VERSION` when `user_version` is a nonzero value
/// other than [`SCHEMA_VERSION`].
pub fn migrate_schedules(path: &Path) -> Result<(), CacheError> {
    let rows = read_legacy(path)?;
    let rejected = rejected_expressions(&rows);
    if !rejected.is_empty() {
        return Err(rejected_expression(path, &rejected));
    }
    let bodies = schedule_bodies(&rows)?;
    let conn = Connection::open(path).map_err(|error| {
        CacheError::store_failed(
            format!("open {} for schedule migration", path.display()),
            error,
        )
    })?;
    SqliteStore::commit_schedule_migration(&conn, path, &bodies)
}

/// Whether `path` still has the v2 `sc_cron_schedule` table.
///
/// A missing file is `Ok(false)`. A read failure is returned.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when `sqlite_master` cannot be read.
pub fn legacy_schedule_present(path: &Path) -> Result<bool, CacheError> {
    if !path.is_file() {
        return Ok(false);
    }
    let conn = rusqlite::Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| CacheError::store_failed("read sqlite_master", error))?;
    let present = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
            [],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| CacheError::store_failed("read sqlite_master", error))?;
    Ok(present.is_some())
}

/// Replaces one stored expression on the already-open handle and does not migrate.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when `expr` is not six fields, seven fields, or
/// an `@macro`. The file is unchanged in that case.
pub fn repair_schedule_expr(
    conn: &Connection,
    path: &Path,
    name: &str,
    expr: &str,
) -> Result<(), CacheError> {
    let _parsed = CronExpr::parse(expr).map_err(|_error| CacheError::ScheduleInvalid {
        detail: format!(
            "{name}={expr} is rejected; the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
        ),
        field: "cron",
        reason: ScheduleReason::OutOfRange,
    })?;
    SqliteStore::replace_legacy_expr(conn, path, name, expr)
}

fn read_legacy(path: &Path) -> Result<Vec<LegacyRow>, CacheError> {
    let conn = rusqlite::Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| CacheError::store_failed(format!("read {}", path.display()), error))?;
    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| {
            CacheError::store_failed(format!("read user_version in {}", path.display()), error)
        })?;
    if version != 0 && version != SCHEMA_VERSION {
        return Err(CacheError::SchemaVersion {
            detail: format!(
                "{} is cache schema {version}, this code is {SCHEMA_VERSION}",
                path.display()
            ),
        });
    }
    let has_legacy: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
            [],
            |row| row.get(0),
        )
        .map_err(|error| {
            CacheError::store_failed(format!("read sqlite_master in {}", path.display()), error)
        })?;
    if has_legacy == 0 {
        return Err(missing_table(path));
    }
    let recorded = match conn.query_row(
        &format!("SELECT value FROM meta WHERE key = '{SC_CRON_SCHEDULE_VERSION_KEY}'"),
        [],
        |row| row.get::<_, String>(0),
    ) {
        Ok(value) => Some(value),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(error) => {
            return Err(CacheError::store_failed(
                format!("read {SC_CRON_SCHEDULE_VERSION_KEY} in {}", path.display()),
                error,
            ));
        }
    };
    if recorded.as_deref() != Some(LEGACY_VERSION) {
        return Err(wrong_version(path, recorded.as_deref()));
    }
    let mut statement = conn
        .prepare(
            "SELECT name, expr, timeout_ms, payload, enabled FROM sc_cron_schedule
             WHERE ended_at IS NULL ORDER BY name",
        )
        .map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
    let rows = statement
        .query_map([], |row| {
            let expr: String = row.get(1)?;
            let cron = CronExpr::parse(&expr).ok();
            Ok(LegacyRow {
                name: row.get(0)?,
                expr,
                timeout_ms: row.get(2)?,
                payload: row.get(3)?,
                enabled: row.get::<_, i64>(4)? != 0,
                cron,
            })
        })
        .map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|error| {
        CacheError::store_failed(
            format!("read sc_cron_schedule in {}", path.display()),
            error,
        )
    })
}

fn rejected_expressions(rows: &[LegacyRow]) -> Vec<RejectedExpr> {
    rows.iter()
        .filter(|row| row.cron.is_none())
        .map(|row| RejectedExpr {
            name: row.name.clone(),
            expr: row.expr.clone(),
        })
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
        let timeout = u64::try_from(row.timeout_ms).map_err(|_| CacheError::ScheduleInvalid {
            detail: format!(
                "{} has timeout_ms {} outside 1..=86400000",
                row.name, row.timeout_ms
            ),
            field: "timeout_ms",
            reason: ScheduleReason::OutOfRange,
        })?;
        let timeout = Duration::from_millis(timeout);
        if !(Duration::from_millis(1)..=Duration::from_secs(24 * 60 * 60)).contains(&timeout) {
            return Err(CacheError::ScheduleInvalid {
                detail: format!(
                    "{} has timeout_ms {} outside 1..=86400000",
                    row.name, row.timeout_ms
                ),
                field: "timeout_ms",
                reason: ScheduleReason::OutOfRange,
            });
        }
        let cron = row.cron.clone().ok_or_else(|| {
            rejected_expression(
                Path::new(""),
                &[RejectedExpr {
                    name: row.name.clone(),
                    expr: row.expr.clone(),
                }],
            )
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
        let payload: Value = serde_json::from_str(&row.payload).map_err(|error| {
            CacheError::store_failed(format!("decode the stored payload of {}", row.name), error)
        })?;
        SyncPayload::decode(&payload)?;
        let created = schedule_from_new(
            NewSchedule {
                name: row.name.clone(),
                cron: row.expr.clone(),
                job: Job {
                    kind: JobKind::new(kind).expect("job kind"),
                    spec: payload.clone(),
                    timeout,
                },
                input: payload,
            },
            cron,
            enabled,
        )?;
        out.push(LegacyScheduleRow {
            name: row.name.clone(),
            body: serde_json::to_string(&created).map_err(|error| {
                CacheError::store_failed(format!("encode the migrated row {}", row.name), error)
            })?,
        });
    }
    Ok(out)
}

/// Builds the stored schedule from `new`. The id in the document is the
/// generated-key placeholder `Cron::add` writes; the table column is the id.
fn schedule_from_new(
    new: NewSchedule,
    cron: CronExpr,
    enabled: bool,
) -> Result<Schedule, CacheError> {
    let next_due_at = cron::Schedule::from_str(cron.as_str())
        .ok()
        .and_then(|schedule| schedule.after(&chrono::Utc::now()).next())
        .unwrap_or(chrono::DateTime::<chrono::Utc>::MAX_UTC);
    Ok(Schedule {
        id: ScheduleId::from(0),
        name: new.name,
        cron,
        job: new.job,
        input: new.input,
        enabled,
        next_due_at,
        last_run_at: None,
        last_error: None,
    })
}

fn missing_table(path: &Path) -> CacheError {
    CacheError::ScheduleInvalid {
        detail: format!(
            "{} has no sc_cron_schedule table to migrate",
            path.display()
        ),
        field: "table",
        reason: ScheduleReason::NoBuiltinRow,
    }
}

fn wrong_version(path: &Path, found: Option<&str>) -> CacheError {
    let found = found.unwrap_or("absent");
    CacheError::ScheduleInvalid {
        detail: format!(
            "{} has {SC_CRON_SCHEDULE_VERSION_KEY} {found}, this code migrates version {LEGACY_VERSION}",
            path.display()
        ),
        field: SC_CRON_SCHEDULE_VERSION_KEY,
        reason: ScheduleReason::OutOfRange,
    }
}

fn rejected_expression(path: &Path, rows: &[RejectedExpr]) -> CacheError {
    let listed = rows
        .iter()
        .map(|row| format!("{}={}", row.name, row.expr))
        .collect::<Vec<_>>()
        .join(", ");
    let where_ = if path.as_os_str().is_empty() {
        String::new()
    } else {
        format!("{} ", path.display())
    };
    CacheError::ScheduleInvalid {
        detail: format!(
            "{where_}rejected {listed}; the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
        ),
        field: "cron",
        reason: ScheduleReason::OutOfRange,
    }
}
