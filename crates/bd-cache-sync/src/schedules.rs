//! Schedule verbs on `Cron<SharedDb>` and `NewSchedule`.
//!
//! Five-field input is rejected before any write. Each verb's row changes are
//! one transaction on the daemon's open database. `use_builtin` only enables
//! the built-in row. `use_python` records the interpreter, module, timeout,
//! and environment.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bd_cache_model::{
    CacheError, DEFAULT_BUDGET_MS, DEFAULT_HOOK_RESERVE_MS, ScheduleReason, SyncRow,
};
use sc_cron::{Cron, CronError, CronExpr, NewSchedule, Schedule};
use sc_invoke::{Job, JobKind};
use sc_runtime_db_sqlite::SharedDb;
use sc_storage::{Filter, Query, Reader, Transactional, Tx};
use serde_json::{Value, json};

use super::payload::{DEFAULT_PYTHON_TIMEOUT_MS, SyncPayload, job_kind};

/// One stored sync row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleView {
    /// `bd-cache.sync.builtin` or `bd-cache.sync.python`.
    pub name: String,
    /// The stored expression.
    pub expr: String,
    /// Whether the row is enabled. This is not a table column.
    pub enabled: bool,
}

/// `sync use-python`'s inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsePython {
    /// Absolute interpreter.
    pub interpreter: PathBuf,
    /// Dotted module.
    pub module: String,
    /// `--timeout-ms`. `None` is the default.
    pub timeout: Option<Duration>,
    /// `--env` names.
    pub env: Vec<String>,
    /// Expression. `None` keeps the built-in row's expression, or `@daily`.
    pub cron: Option<String>,
}

/// The extra time a stored job is given past its budget.
const JOB_TIMEOUT_MARGIN: Duration = Duration::from_millis(10_000);

/// `schedule set`'s inputs beyond the expression.
///
/// Times are [`Duration`]. Milliseconds appear only in the stored JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleSet {
    /// The cron expression.
    pub expr: String,
    /// `--budget-ms`.
    pub budget_ms: Option<Duration>,
    /// `--hook-reserve-ms`.
    pub hook_reserve_ms: Option<Duration>,
    /// `--post-sync`.
    pub post_sync: Option<String>,
    /// Hook interpreter.
    pub python: Option<PathBuf>,
    /// `--env` names.
    pub env: Vec<String>,
}

fn reject_expr(expr: &str) -> Result<CronExpr, CacheError> {
    CronExpr::parse(expr).map_err(|_| {
        let fields: Vec<&str> = expr.split_whitespace().collect();
        let six = if fields.len() == 5 {
            format!("0 {}", fields.join(" "))
        } else {
            expr.to_owned()
        };
        CacheError::ScheduleInvalid {
            detail: format!(
                "{expr} is rejected; the six-field form is {six}; the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
            ),
            field: "cron",
            reason: ScheduleReason::OutOfRange,
        }
    })
}

fn store_failed(step: &str, error: CronError) -> CacheError {
    CacheError::store_failed(step, CronFailure(error))
}

fn storage_failed(step: &str, error: sc_storage::StorageError) -> CacheError {
    CacheError::store_failed(step, error)
}

pub struct CronFailure(CronError);

pub fn cron_failure(error: CronError) -> CronFailure {
    CronFailure(error)
}

impl std::fmt::Debug for CronFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("CronFailure").field(&self.0).finish()
    }
}

impl std::fmt::Display for CronFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            CronError::InvalidCron(text) => write!(formatter, "invalid cron expression {text}"),
            CronError::NotFound(id) => write!(formatter, "schedule {} was not found", id.get()),
            CronError::Storage(error) => write!(formatter, "{error}"),
            CronError::Invoke(error) => formatter.write_str(&error.message),
            CronError::LimitReached { limit } => {
                write!(formatter, "the schedule table is at its limit of {limit}")
            }
        }
    }
}

impl std::error::Error for CronFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            CronError::Storage(error) => Some(error),
            _ => None,
        }
    }
}

/// The stored name and job kind of `row`. One match owns both.
fn stored(row: SyncRow) -> (&'static str, JobKind) {
    (row.as_str(), job_kind(row))
}

fn row_from_new(new: NewSchedule, parsed: CronExpr, enabled: bool) -> Result<Schedule, CacheError> {
    let next_due_at = parsed
        .as_str()
        .parse::<cron::Schedule>()
        .ok()
        .and_then(|schedule| schedule.upcoming(chrono::Utc).next())
        .ok_or_else(|| CacheError::ScheduleInvalid {
            detail: format!("{} has no next due time", new.name),
            field: "cron",
            reason: ScheduleReason::OutOfRange,
        })?;
    Ok(Schedule {
        id: sc_cron::ScheduleId::from(0),
        name: new.name,
        cron: parsed,
        job: new.job,
        input: new.input,
        enabled,
        next_due_at,
        last_run_at: None,
        last_error: None,
    })
}

async fn write_rows<F>(db: &SharedDb, step: &str, mutate: F) -> Result<(), CacheError>
where
    F: FnMut(&mut Vec<Schedule>) -> Result<(), CacheError> + Send + 'static,
{
    let db = db.clone();
    // The transaction callback is `Fn` and may run again after a retry, so the
    // `FnMut` step is shared. A poisoned lock is that previous attempt's panic;
    // recovering it lets the retry call the closure.
    let mutate = std::sync::Arc::new(std::sync::Mutex::new(mutate));
    db.transaction(move |tx| {
        let mutate = std::sync::Arc::clone(&mutate);
        Box::pin(async move {
            let mut rows = tx.select::<Schedule>(&Query::new(Filter::all())).await?;
            let changed = {
                let mut mutate = mutate.lock().unwrap_or_else(|error| error.into_inner());
                mutate(&mut rows)
            };
            if let Err(error) = changed {
                return Ok(Err(error));
            }
            for row in &rows {
                if row.id.get() == 0 {
                    tx.insert(row).await?;
                } else {
                    tx.upsert(row).await?;
                }
            }
            Ok(Ok(()))
        })
    })
    .await
    .map_err(|error| storage_failed(step, error))?
}

fn millis_of(timeout: Duration) -> u64 {
    u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX)
}

fn builtin_payload(set: &ScheduleSet) -> Result<Value, CacheError> {
    let mut value = json!({
        "target": "builtin",
        "budget_ms": millis_of(set.budget_ms.unwrap_or(Duration::from_millis(DEFAULT_BUDGET_MS))),
        "hook_reserve_ms": millis_of(set.hook_reserve_ms.unwrap_or(Duration::from_millis(DEFAULT_HOOK_RESERVE_MS))),
    });
    if let Some(post_sync) = &set.post_sync {
        let python = set
            .python
            .as_ref()
            .ok_or_else(|| CacheError::ScheduleInvalid {
                detail: "--post-sync needs --python".into(),
                field: "python",
                reason: ScheduleReason::NotAbsolute,
            })?;
        value["hook"] = json!({
            "interpreter": python,
            "function": post_sync,
            "env": set.env,
        });
    }
    SyncPayload::decode(&value)?;
    Ok(value)
}

/// `schedule set` for the built-in row.
///
/// A new built-in row is enabled when the Python row is not. An existing
/// built-in row keeps its flag. A row written enabled disables the Python
/// row in the same transaction.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a five-field expression, before any write.
pub async fn set(db: &SharedDb, set: &ScheduleSet) -> Result<(), CacheError> {
    let parsed = reject_expr(&set.expr)?;
    let payload = builtin_payload(set)?;
    if let SyncPayload::Builtin(builtin) = &SyncPayload::decode(&payload)?
        && let Some(hook) = &builtin.hook
    {
        hook.interpreter()
            .check_import(hook.env().child_env(Vec::new()))
            .await?;
    }
    let expr = set.expr.clone();
    let timeout = set
        .budget_ms
        .unwrap_or(Duration::from_millis(DEFAULT_BUDGET_MS))
        .saturating_add(JOB_TIMEOUT_MARGIN);
    write_rows(db, "set the built-in schedule", move |rows| {
        let python_enabled = rows
            .iter()
            .any(|row| SyncRow::Python.names(&row.name) && row.enabled);
        let enabled = rows
            .iter()
            .find(|row| SyncRow::Builtin.names(&row.name))
            .map_or(!python_enabled, |row| row.enabled);
        if let Some(row) = rows
            .iter_mut()
            .find(|row| SyncRow::Builtin.names(&row.name))
        {
            row.cron = parsed.clone();
            row.job.spec = payload.clone();
            row.job.timeout = timeout;
            row.input = payload.clone();
            row.enabled = enabled;
        } else {
            let (name, job_kind) = stored(SyncRow::Builtin);
            rows.push(row_from_new(
                NewSchedule {
                    name: name.to_owned(),
                    cron: expr.clone(),
                    job: Job {
                        kind: job_kind,
                        spec: payload.clone(),
                        timeout,
                    },
                    input: payload.clone(),
                },
                parsed.clone(),
                enabled,
            )?);
        }
        if enabled {
            for row in rows
                .iter_mut()
                .filter(|row| SyncRow::Python.names(&row.name))
            {
                row.enabled = false;
            }
        }
        Ok(())
    })
    .await
}

/// `schedule show`.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the table cannot be read.
pub async fn show(cron: &Cron<SharedDb>) -> Result<Vec<ScheduleView>, CacheError> {
    let rows = cron
        .list()
        .await
        .map_err(|error| store_failed("show schedules", error))?;
    Ok(rows
        .into_iter()
        .filter(|row| SyncRow::Builtin.names(&row.name) || SyncRow::Python.names(&row.name))
        .map(|row| ScheduleView {
            name: row.name,
            expr: row.cron.as_str().to_owned(),
            enabled: row.enabled,
        })
        .collect())
}

/// `schedule enable` or `schedule disable` for the built-in row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when there is no built-in row, or enable would
/// leave both sync rows enabled.
pub async fn set_enabled(db: &SharedDb, enabled: bool) -> Result<(), CacheError> {
    write_rows(db, "set the built-in schedule flag", move |rows| {
        if !rows.iter().any(|row| SyncRow::Builtin.names(&row.name)) {
            return Err(CacheError::ScheduleInvalid {
                detail: "no built-in sync row".into(),
                field: "schedule",
                reason: ScheduleReason::NoBuiltinRow,
            });
        }
        if enabled
            && rows
                .iter()
                .any(|row| SyncRow::Python.names(&row.name) && row.enabled)
        {
            return Err(CacheError::ScheduleInvalid {
                detail: "the Python sync row is enabled".into(),
                field: "schedule",
                reason: ScheduleReason::PythonSyncEnabled,
            });
        }
        {
            let Some(builtin) = rows
                .iter_mut()
                .find(|row| SyncRow::Builtin.names(&row.name))
            else {
                return Err(CacheError::ScheduleInvalid {
                    detail: "no built-in sync row".into(),
                    field: "schedule",
                    reason: ScheduleReason::NoBuiltinRow,
                });
            };
            builtin.enabled = enabled;
        }
        if enabled {
            for row in rows
                .iter_mut()
                .filter(|row| SyncRow::Python.names(&row.name))
            {
                row.enabled = false;
            }
        }
        Ok(())
    })
    .await
}

/// `schedule clear` removes the built-in row.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the table cannot be updated.
pub async fn clear(db: &SharedDb) -> Result<bool, CacheError> {
    let db = db.clone();
    db.transaction(move |tx| {
        Box::pin(async move {
            let rows = tx.select::<Schedule>(&Query::new(Filter::all())).await?;
            let Some(builtin) = rows
                .into_iter()
                .find(|row| SyncRow::Builtin.names(&row.name))
            else {
                return Ok(false);
            };
            tx.delete::<Schedule>(&[sc_storage::StorageValue::Integer(builtin.id.get())])
                .await?;
            Ok(true)
        })
    })
    .await
    .map_err(|error| storage_failed("clear the built-in schedule", error))
}

/// `sync use-python`.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a rejected expression or an interpreter the
/// payload check refuses.
pub async fn use_python(
    db: &SharedDb,
    cache_path: &Path,
    request: &UsePython,
) -> Result<(), CacheError> {
    let existing = Reader::<Schedule>::select(db, &Query::new(Filter::all()))
        .await
        .map_err(|error| storage_failed("read schedules", error))?;
    let expr = request.cron.clone().unwrap_or_else(|| {
        existing
            .iter()
            .find(|row| SyncRow::Builtin.names(&row.name))
            .map(|row| row.cron.as_str().to_owned())
            .unwrap_or_else(|| "@daily".to_owned())
    });
    let parsed = reject_expr(&expr)?;
    let timeout_ms = request
        .timeout
        .map(millis_of)
        .unwrap_or(DEFAULT_PYTHON_TIMEOUT_MS);
    let payload = json!({
        "target": "python",
        "interpreter": request.interpreter,
        "module": request.module,
        "cache_path": cache_path,
        "env": request.env,
        "timeout_ms": timeout_ms,
    });
    let decoded = SyncPayload::decode(&payload)?;
    if let SyncPayload::Python(python) = &decoded {
        python
            .interpreter()
            .check_import(python.env().child_env(Vec::new()))
            .await?;
    }
    let timeout = Duration::from_millis(timeout_ms);
    write_rows(db, "enable the python schedule", move |rows| {
        for row in rows
            .iter_mut()
            .filter(|row| SyncRow::Builtin.names(&row.name))
        {
            row.enabled = false;
        }
        if let Some(row) = rows.iter_mut().find(|row| SyncRow::Python.names(&row.name)) {
            row.cron = parsed.clone();
            row.enabled = true;
            row.job.spec = payload.clone();
            row.job.timeout = timeout;
            row.input = payload.clone();
        } else {
            let (name, job_kind) = stored(SyncRow::Python);
            rows.push(row_from_new(
                NewSchedule {
                    name: name.to_owned(),
                    cron: expr.clone(),
                    job: Job {
                        kind: job_kind,
                        spec: payload.clone(),
                        timeout,
                    },
                    input: payload.clone(),
                },
                parsed.clone(),
                true,
            )?);
        }
        Ok(())
    })
    .await
}

/// `sync use-builtin` enables the built-in row and disables the Python row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when the built-in row is absent.
pub async fn use_builtin(db: &SharedDb) -> Result<(), CacheError> {
    write_rows(db, "enable the built-in schedule", |rows| {
        if !rows.iter().any(|row| SyncRow::Builtin.names(&row.name)) {
            return Err(CacheError::ScheduleInvalid {
                detail: "no built-in sync row".into(),
                field: "schedule",
                reason: ScheduleReason::NoBuiltinRow,
            });
        }
        for row in rows.iter_mut() {
            if SyncRow::Builtin.names(&row.name) {
                row.enabled = true;
            } else if SyncRow::Python.names(&row.name) {
                row.enabled = false;
            }
        }
        Ok(())
    })
    .await
}
