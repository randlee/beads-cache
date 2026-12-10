//! Registers the built-in and Python sync jobs on the daemon's invoker set.
//!
//! A tick of either row runs on the installed cache. `cache-builtin` calls
//! [`bd_cache_sync::run_builtin`]. `cache-python` spawns the interpreter. Neither
//! returns `InvalidSpec` for a spec that [`bd_cache_sync::payload::SyncPayload::decode`]
//! accepted.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bd_cache::Cache;
use bd_cache_model::{CacheConfig, CacheError};
use bd_cache_store::{FlockDrainLock, SqliteStore};
use sc_bd_cli::BdCli;
#[cfg(not(test))]
use sc_bd_cli::ProjectLocks;
use sc_beads::{Clock, ProjectRef, SystemClock};
use sc_invoke::{Env, ErrorKind as InvokeErrorKind};
use sc_invoke::{InvokeError, Invoker, Job, JobKind, Output};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use bd_cache_model::SyncRow;
use bd_cache_sync::control::StopFlag;
use bd_cache_sync::lease::new_run_id;
use bd_cache_sync::payload::{SyncPayload, job_kind};
use bd_cache_sync::run::{RunContext, run_builtin};

/// The built-in sync job. Its run is [`run_builtin`].
pub(crate) struct CacheBuiltinJob {
    store: SqliteStore,
    path: PathBuf,
}

/// The Python sync job. Its run is the Rust spawn adapted from `python_job`.
pub(crate) struct CachePythonJob {
    store: SqliteStore,
    path: PathBuf,
}

fn invoke_failed(error: impl std::fmt::Display) -> InvokeError {
    let message = error.to_string();
    let kind = if message.contains("BD_CACHE.TICK_IN_FLIGHT") {
        InvokeErrorKind::SpawnFailed
    } else {
        InvokeErrorKind::Exited { code: None }
    };
    InvokeError { kind, message }
}

fn stamp_run_id(mut error: InvokeError, run_id: &str) -> InvokeError {
    if !error.message.contains("run_id=") {
        error.message = format!("{} run_id={run_id}", error.message);
    }
    error
}

fn cache_invoke(error: CacheError) -> InvokeError {
    match error {
        CacheError::TickInFlight { detail, .. } => InvokeError {
            kind: InvokeErrorKind::SpawnFailed,
            message: detail,
        },
        CacheError::TickRunFailed {
            detail,
            reason,
            run_id,
            ..
        } if reason == bd_cache_model::TickRunReason::Timeout => InvokeError {
            kind: InvokeErrorKind::TimedOut,
            message: format!("{detail} run_id={}", run_id.as_str()),
        },
        CacheError::TickRunFailed {
            detail,
            run_id,
            exit_status,
            ..
        } => InvokeError {
            kind: InvokeErrorKind::Exited { code: exit_status },
            message: format!("{detail} run_id={}", run_id.as_str()),
        },
        other => InvokeError {
            kind: InvokeErrorKind::Exited { code: None },
            message: format!("{} {}", other.code(), other.detail()),
        },
    }
}

fn cache_backend(clock: Arc<dyn Clock>) -> BdCli {
    #[cfg(test)]
    {
        let _ = clock;
        let manual = Arc::new(sc_beads::testing::ManualClock::new("2026-10-23T10:00:00Z"));
        BdCli::with_invoker(Box::new(sc_bd_cli::testing::FakeBd::new(manual)))
    }
    #[cfg(not(test))]
    {
        BdCli::new_with_clock("bd", Arc::new(ProjectLocks::new()), clock)
    }
}

#[async_trait::async_trait]
impl Invoker for CacheBuiltinJob {
    fn kind(&self) -> JobKind {
        job_kind(SyncRow::Builtin)
    }

    fn validate(&self, spec: &Value) -> Result<(), InvokeError> {
        SyncPayload::decode(spec)
            .map(|_| ())
            .map_err(|error| InvokeError {
                kind: InvokeErrorKind::InvalidSpec,
                message: error.to_string(),
            })
    }

    async fn invoke(
        &self,
        job: &Job,
        _input: &Value,
        _env: &Env,
        cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        if cancel.is_cancelled() {
            return Err(InvokeError {
                kind: InvokeErrorKind::Cancelled,
                message: "the built-in sync row was cancelled".into(),
            });
        }
        let SyncPayload::Builtin(payload) = SyncPayload::decode(&job.spec).map_err(cache_invoke)?
        else {
            return Err(invoke_failed(
                "cache-builtin was given a python payload; the row was not run",
            ));
        };
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let backend = cache_backend(Arc::clone(&clock));
        let cache = Cache::new(
            CacheConfig::new(ProjectRef::local(None), Vec::new()),
            self.store.clone(),
            FlockDrainLock::for_cache_file(&self.path),
            backend,
            Arc::clone(&clock),
        )
        .map_err(cache_invoke)?;
        let shared = Arc::new(Mutex::new(cache));
        let ctx = RunContext {
            row: SyncRow::Builtin,
            period: None,
            cache_path: self.path.clone(),
            beads_dir: None,
            repo_root: self.path.parent().unwrap_or(Path::new(".")).to_path_buf(),
            stop: StopFlag::new(),
            kill: StopFlag::new(),
            expire: StopFlag::new(),
            holder_pid: std::process::id(),
            client_gone: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            lease_db: Some(self.store.database()),
        };
        let run_id = new_run_id(clock.now_utc().unix().saturating_mul(1000));
        let shown = run_id.as_str().to_owned();
        let reply = run_builtin(&shared, &payload, &ctx, run_id)
            .await
            .map_err(|error| stamp_run_id(cache_invoke(error), &shown))?;
        Ok(vec![json!({
            "outcome": reply.outcome,
            "run_id": shown,
        })])
    }
}

#[async_trait::async_trait]
impl Invoker for CachePythonJob {
    fn kind(&self) -> JobKind {
        job_kind(SyncRow::Python)
    }

    fn validate(&self, spec: &Value) -> Result<(), InvokeError> {
        SyncPayload::decode(spec)
            .map(|_| ())
            .map_err(|error| InvokeError {
                kind: InvokeErrorKind::InvalidSpec,
                message: error.to_string(),
            })
    }

    async fn invoke(
        &self,
        job: &Job,
        _input: &Value,
        _env: &Env,
        cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        if cancel.is_cancelled() {
            return Err(InvokeError {
                kind: InvokeErrorKind::Cancelled,
                message: "the python sync row was cancelled".into(),
            });
        }
        let SyncPayload::Python(payload) = SyncPayload::decode(&job.spec).map_err(cache_invoke)?
        else {
            return Err(invoke_failed(
                "cache-python was given a built-in payload; the row was not run",
            ));
        };
        let finished =
            bd_cache_sync::python_job::run(&self.store, &self.path, &payload, job.timeout)
                .await
                .map_err(cache_invoke)?;
        let stderr = if finished.stderr.is_empty() {
            format!("the python sync row for {} exited", self.path.display())
        } else {
            finished.stderr
        };
        let stderr = format!("{stderr} run_id={}", finished.run_id.as_str());
        match finished.status {
            None => Err(InvokeError {
                kind: InvokeErrorKind::TimedOut,
                message: stderr,
            }),
            Some(status) if status.success() => Ok(vec![json!({
                "exit_status": 0,
                "run_id": finished.run_id.as_str(),
            })]),
            Some(status) => Err(InvokeError {
                kind: InvokeErrorKind::Exited {
                    code: status.code(),
                },
                message: stderr,
            }),
        }
    }
}

/// The two sync jobs, bound to the daemon's already-open cache.
pub(crate) fn jobs(store: SqliteStore, cache_path: PathBuf) -> Vec<Box<dyn Invoker>> {
    vec![
        Box::new(CacheBuiltinJob {
            store: store.clone(),
            path: cache_path.clone(),
        }),
        Box::new(CachePythonJob {
            store,
            path: cache_path,
        }),
    ]
}
