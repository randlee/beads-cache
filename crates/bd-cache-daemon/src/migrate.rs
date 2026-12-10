//! Explicit move of v2 `sc_cron_schedule` rows onto `sc_cron_schedules`.
//!
//! Ordinary open does not call this. A five-field expression fails before a
//! shared database is opened, so the file is unchanged. The commit and a
//! legacy expression replace run on the one handle the caller opened.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use std::sync::Arc;

use bd_cache_model::{CacheError, ScheduleReason, SyncRow};
use bd_cache_store::{
    Connection, LegacyScheduleRow, SC_CRON_SCHEDULE_VERSION_KEY, SCHEMA_VERSION, SqliteStore,
};
use rusqlite::{OpenFlags, OptionalExtension};
use sc_cron::{Cron, CronApp, CronExpr, NewSchedule, Schedule};
use sc_invoke::{Env, InvokeError, Invoker, Job, Output};
use sc_runtime_db_sqlite::{SharedDb, SqlReader, SqliteObservability, SqliteObservabilityEvent};
use sc_storage::{StorageError, StorageValue, Transactional};
use serde_json::Value;

use bd_cache_sync::payload::{SyncPayload, job_kind};

const LEGACY_VERSION: &str = "2";
const SCHEDULES_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sc_cron_schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, body TEXT NOT NULL);";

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
    let claimed = SqliteStore::open_claimed(path)?;
    SqliteStore::commit_schedule_migration(&claimed.conn, path, &bodies)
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
    expr: &CronExpr,
) -> Result<(), CacheError> {
    SqliteStore::replace_legacy_expr(conn, path, name, expr.as_str())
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
        .any(|row| row.name == SyncRow::Builtin.as_str() && row.enabled);
    let python_on = rows
        .iter()
        .any(|row| row.name == SyncRow::Python.as_str() && row.enabled);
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
        if cron::Schedule::from_str(cron.as_str())
            .ok()
            .and_then(|schedule| schedule.after(&chrono::Utc::now()).next())
            .is_none()
        {
            return Err(CacheError::ScheduleInvalid {
                detail: format!("{} has no next due time", row.name),
                field: "cron",
                reason: ScheduleReason::OutOfRange,
            });
        }
        let enabled = match row.name.as_str() {
            name if name == SyncRow::Builtin.as_str() => row.enabled,
            name if name == SyncRow::Python.as_str() => python_enabled && row.enabled,
            _ => row.enabled,
        };
        let sync_row = if row.name == SyncRow::Python.as_str() {
            SyncRow::Python
        } else {
            SyncRow::Builtin
        };
        let payload: Value = serde_json::from_str(&row.payload).map_err(|error| {
            CacheError::store_failed(format!("decode the stored payload of {}", row.name), error)
        })?;
        SyncPayload::decode(&payload)?;
        let body = body_from_add(
            NewSchedule {
                name: row.name.clone(),
                cron: cron.as_str().to_owned(),
                job: Job {
                    kind: job_kind(sync_row),
                    spec: payload.clone(),
                    timeout,
                },
                input: payload,
            },
            enabled,
        )?;
        out.push(LegacyScheduleRow {
            name: row.name.clone(),
            body,
        });
    }
    Ok(out)
}

/// The JSON `Cron::add` writes for `new`, then `set_enabled` when `enabled` is false.
fn body_from_add(new: NewSchedule, enabled: bool) -> Result<String, CacheError> {
    drive(body_from_add_at(new, enabled))
}

async fn body_from_add_at(new: NewSchedule, enabled: bool) -> Result<String, CacheError> {
    let db = SharedDb::open_in_memory_with_observability(Arc::new(QuietSqlite))
        .map_err(|error| CacheError::store_failed("open a scratch schedule database", error))?;
    db.apply_schema(SCHEDULES_SCHEMA)
        .map_err(|error| CacheError::store_failed("create the scratch schedule table", error))?;
    let mut invokers = sc_invoke::Invokers::new();
    invokers
        .register(Box::new(AcceptKind {
            kind: new.job.kind.clone(),
        }))
        .map_err(|error| CacheError::store_failed("register the migrated job", error))?;
    let cron = Cron::new(db.clone(), Arc::new(invokers), Arc::new(QuietApp));
    let name = new.name.clone();
    let id = cron.add(new).await.map_err(|error| {
        CacheError::store_failed(
            format!("add the migrated row {name}"),
            bd_cache_sync::schedules::cron_failure(error),
        )
    })?;
    if !enabled {
        cron.set_enabled(&id, false).await.map_err(|error| {
            CacheError::store_failed(
                format!("disable the migrated row {name}"),
                bd_cache_sync::schedules::cron_failure(error),
            )
        })?;
    }
    let body = db
        .transaction(move |tx| {
            let name = name.clone();
            Box::pin(async move {
                let rows = SqlReader::query(
                    tx,
                    "SELECT body FROM sc_cron_schedules WHERE name = ?",
                    &[StorageValue::Text(name)],
                )
                .await?;
                match rows.into_iter().next().and_then(|mut row| row.pop()) {
                    Some(StorageValue::Text(body)) => Ok(body),
                    _ => Err(StorageError::invalid(
                        "the migrated schedule body was missing",
                    )),
                }
            })
        })
        .await
        .map_err(|error| CacheError::store_failed("read the migrated schedule body", error))?;
    Ok(body)
}

fn drive<T: Send>(future: impl std::future::Future<Output = T> + Send) -> T {
    if tokio::runtime::Handle::try_current().is_err() {
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread runtime")
            .block_on(future);
    }
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a current-thread runtime")
                    .block_on(future)
            })
            .join()
            .unwrap_or_else(|error| std::panic::resume_unwind(error))
    })
}

struct QuietSqlite;

impl SqliteObservability for QuietSqlite {
    fn emit(&self, _event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        Ok(())
    }
}

struct QuietApp;

#[async_trait::async_trait]
impl CronApp for QuietApp {
    fn env(&self, _schedule: &Schedule) -> Result<Env, InvokeError> {
        Ok(Env::new())
    }
}

struct AcceptKind {
    kind: sc_invoke::JobKind,
}

#[async_trait::async_trait]
impl Invoker for AcceptKind {
    fn kind(&self) -> sc_invoke::JobKind {
        self.kind.clone()
    }

    fn validate(&self, spec: &Value) -> Result<(), InvokeError> {
        SyncPayload::decode(spec)
            .map(|_| ())
            .map_err(|error| InvokeError {
                kind: sc_invoke::ErrorKind::InvalidSpec,
                message: error.to_string(),
            })
    }

    async fn invoke(
        &self,
        _job: &Job,
        _input: &Value,
        _env: &Env,
        _cancel: tokio_util::sync::CancellationToken,
    ) -> Result<Output, InvokeError> {
        Ok(Vec::new())
    }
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
        reason: ScheduleReason::WrongLegacyVersion,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NewSchedule {
        NewSchedule {
            name: SyncRow::Builtin.as_str().to_owned(),
            cron: "0 0 * * * *".to_owned(),
            job: Job {
                kind: job_kind(SyncRow::Builtin),
                spec: serde_json::json!({
                    "target": "builtin",
                    "budget_ms": 25000,
                    "hook_reserve_ms": 5000
                }),
                timeout: Duration::from_secs(35),
            },
            input: serde_json::json!({
                "target": "builtin",
                "budget_ms": 25000,
                "hook_reserve_ms": 5000
            }),
        }
    }

    #[tokio::test]
    async fn the_migrated_body_is_what_add_writes() {
        let migrated = body_from_add(sample(), false).expect("migrated body");
        let direct = body_from_add_at(sample(), false).await.expect("direct add");
        assert_eq!(migrated, direct);
        assert!(!migrated.contains("262143"), "{migrated}");
        let value: serde_json::Value = serde_json::from_str(&migrated).unwrap();
        assert_eq!(value["enabled"], false);
        assert_eq!(value["name"], SyncRow::Builtin.as_str());
    }
}
