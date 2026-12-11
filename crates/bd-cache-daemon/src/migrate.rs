//! Explicit move of v2 `sc_cron_schedule` rows onto `sc_cron_schedules`.
//!
//! Ordinary open does not call this. The legacy rows are read on the shared
//! database's reader pool (`read_snapshot_async`). A rejected expression
//! returns before the migration write, and that read puts a rollback journal
//! back, so the file is unchanged. The commit runs on the one handle opened
//! for the write.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use std::sync::Arc;

use bd_cache_model::{CacheError, ScheduleReason, SyncRow};
use bd_cache_store::{
    Connection, LegacyScheduleRow, SC_CRON_SCHEDULE_VERSION_KEY, SCHEMA_VERSION, SqliteStore,
};
use sc_cron::{Cron, CronApp, CronExpr, NewSchedule, Schedule};
use sc_invoke::{Env, InvokeError, Invoker, Job, Output};
use sc_runtime_db_sqlite::sync::SqlReader as SyncSqlReader;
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
/// A missing file, and a zero-byte file SQLite has not written yet, are
/// `Ok(false)`. A read failure is returned.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when `sqlite_master` cannot be read.
pub fn legacy_schedule_present(path: &Path) -> Result<bool, CacheError> {
    if !path.is_file() {
        return Ok(false);
    }
    // SQLite leaves a new file at zero bytes until the first write. That file
    // has no legacy table. Opening it here would initialize a database.
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() == 0 => return Ok(false),
        Ok(_) => {}
        Err(error) => return Err(CacheError::store_failed("read sqlite_master", error)),
    }
    SqliteStore::with_shared_read(path, |conn| {
        let rows = conn
            .read_snapshot(|reader: &mut dyn SyncSqlReader| {
                reader.query(
                    "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
                    &[],
                )
            })
            .map_err(|error| CacheError::store_failed("read sqlite_master", error))?;
        Ok(!rows.is_empty())
    })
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
    let loaded = SqliteStore::with_shared_read(path, |conn| load_legacy(conn, path))?;
    if loaded.version != 0 && loaded.version != SCHEMA_VERSION {
        return Err(CacheError::SchemaVersion {
            detail: format!(
                "{} is cache schema {}, this code is {SCHEMA_VERSION}",
                path.display(),
                loaded.version
            ),
        });
    }
    if !loaded.has_table {
        return Err(missing_table(path));
    }
    if loaded.recorded.as_deref() != Some(LEGACY_VERSION) {
        return Err(wrong_version(path, loaded.recorded.as_deref()));
    }
    Ok(loaded.rows)
}

struct LoadedLegacy {
    version: i32,
    has_table: bool,
    recorded: Option<String>,
    rows: Vec<LegacyRow>,
}

fn load_legacy(conn: &Connection, path: &Path) -> Result<LoadedLegacy, CacheError> {
    let version = read_i32(
        conn,
        "PRAGMA user_version",
        Vec::new(),
        path,
        "read user_version",
    )?;
    if version != 0 && version != SCHEMA_VERSION {
        return Ok(LoadedLegacy {
            version,
            has_table: false,
            recorded: None,
            rows: Vec::new(),
        });
    }
    let has_legacy = read_i64(
        conn,
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
        Vec::new(),
        path,
        "read sqlite_master",
    )?;
    if has_legacy == 0 {
        return Ok(LoadedLegacy {
            version,
            has_table: false,
            recorded: None,
            rows: Vec::new(),
        });
    }
    let recorded = read_optional_text(
        conn,
        "SELECT value FROM meta WHERE key = ?",
        vec![StorageValue::Text(SC_CRON_SCHEDULE_VERSION_KEY.to_owned())],
        path,
        &format!("read {SC_CRON_SCHEDULE_VERSION_KEY}"),
    )?;
    if recorded.as_deref() != Some(LEGACY_VERSION) {
        return Ok(LoadedLegacy {
            version,
            has_table: true,
            recorded,
            rows: Vec::new(),
        });
    }
    let table = conn
        .read_snapshot(|reader: &mut dyn SyncSqlReader| {
            reader.query(
                "SELECT name, expr, timeout_ms, payload, enabled FROM sc_cron_schedule
                 WHERE ended_at IS NULL ORDER BY name",
                &[],
            )
        })
        .map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
    let mut rows = Vec::with_capacity(table.len());
    for row in table {
        let name = text_cell(&row, 0).map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
        let expr = text_cell(&row, 1).map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
        let timeout_ms = i64_cell(&row, 2).map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
        let payload = text_cell(&row, 3).map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
        let enabled = i64_cell(&row, 4).map_err(|error| {
            CacheError::store_failed(
                format!("read sc_cron_schedule in {}", path.display()),
                error,
            )
        })?;
        rows.push(LegacyRow {
            name,
            expr: expr.clone(),
            timeout_ms,
            payload,
            enabled: enabled != 0,
            cron: CronExpr::parse(&expr).ok(),
        });
    }
    Ok(LoadedLegacy {
        version,
        has_table: true,
        recorded,
        rows,
    })
}

fn read_i32(
    conn: &Connection,
    sql: &str,
    params: Vec<StorageValue>,
    path: &Path,
    step: &str,
) -> Result<i32, CacheError> {
    let value = read_i64(conn, sql, params, path, step)?;
    i32::try_from(value)
        .map_err(|error| CacheError::store_failed(format!("{step} in {}", path.display()), error))
}

fn read_i64(
    conn: &Connection,
    sql: &str,
    params: Vec<StorageValue>,
    path: &Path,
    step: &str,
) -> Result<i64, CacheError> {
    let rows = snapshot(conn, sql, params).map_err(|error| {
        CacheError::store_failed(format!("{step} in {}", path.display()), error)
    })?;
    match rows.as_slice() {
        [row] => i64_cell(row, 0).map_err(|error| {
            CacheError::store_failed(format!("{step} in {}", path.display()), error)
        }),
        _ => Err(CacheError::store_failed(
            format!("{step} in {}", path.display()),
            std::io::Error::new(std::io::ErrorKind::InvalidData, "expected one row"),
        )),
    }
}

fn read_optional_text(
    conn: &Connection,
    sql: &str,
    params: Vec<StorageValue>,
    path: &Path,
    step: &str,
) -> Result<Option<String>, CacheError> {
    let rows = snapshot(conn, sql, params).map_err(|error| {
        CacheError::store_failed(format!("{step} in {}", path.display()), error)
    })?;
    match rows.as_slice() {
        [] => Ok(None),
        [row] => text_cell(row, 0).map(Some).map_err(|error| {
            CacheError::store_failed(format!("{step} in {}", path.display()), error)
        }),
        _ => Err(CacheError::store_failed(
            format!("{step} in {}", path.display()),
            std::io::Error::new(std::io::ErrorKind::InvalidData, "expected at most one row"),
        )),
    }
}

fn snapshot(
    conn: &Connection,
    sql: &str,
    params: Vec<StorageValue>,
) -> Result<Vec<Vec<StorageValue>>, impl std::error::Error + Send + Sync + 'static> {
    let sql = sql.to_owned();
    conn.read_snapshot(move |reader: &mut dyn SyncSqlReader| reader.query(&sql, &params))
}

fn text_cell(row: &[StorageValue], index: usize) -> Result<String, std::io::Error> {
    match row.get(index) {
        Some(StorageValue::Text(value)) => Ok(value.clone()),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "expected a text column",
        )),
    }
}

fn i64_cell(row: &[StorageValue], index: usize) -> Result<i64, std::io::Error> {
    match row.get(index) {
        Some(StorageValue::Integer(value)) => Ok(*value),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "expected an integer column",
        )),
    }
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
        .any(|row| SyncRow::Builtin.names(&row.name) && row.enabled);
    let python_on = rows
        .iter()
        .any(|row| SyncRow::Python.names(&row.name) && row.enabled);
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
            name if SyncRow::Builtin.names(name) => row.enabled,
            name if SyncRow::Python.names(name) => python_enabled && row.enabled,
            _ => row.enabled,
        };
        let sync_row = if SyncRow::Python.names(&row.name) {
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
