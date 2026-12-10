//! The Python sync row's spawn, adapted onto the daemon's process supervisor.
//!
//! `cache-python` calls [`run`]. The interpreter and module come from the
//! payload [`super::payload::SyncPayload::decode`] already accepted. The child
//! gets `cron.stop` and then `cron.tick` on stdin, an allowlisted environment,
//! and the tick lease between those two events.

use std::ffi::OsString;
use std::future::Future;
use std::path::Path;
use std::process::ExitStatus;
use std::time::Duration;

use bd_cache::Cache;
use bd_cache_model::{CacheError, CacheStore, SyncRow, SyncRunEnd, TickRunReason};
use bd_cache_store::{FlockDrainLock, SqliteStore};
use sc_bd_cli::{BdCli, ProjectLocks};
use sc_beads::{Clock, Deadline, ProjectRef, SystemClock};
use serde_json::{Value, json};

use super::lease::{LeaseTaken, TickLease, new_run_id};
use super::payload::PythonPayload;
use super::process::{ChildSpec, TempCwd, supervise};
use super::text::Redactor;
use super::trust::TrustedCacheFile;

/// What one Python sync invocation left behind.
pub struct PythonRun {
    /// The id minted for this invocation.
    pub run_id: bd_cache_model::RunId,
    /// The tick process status, or `None` when the run was killed.
    pub status: Option<ExitStatus>,
    /// Stderr of the events that ran, redacted and cut to 8 KiB.
    pub stderr: String,
}

const HOOK_PROTOCOL: &str = "sc-cron.hook.v1";

/// Spawns `interpreter -I -m module` for `cron.stop`, takes the tick lease, then
/// spawns `cron.tick`.
///
/// [`PythonRun::status`] is `None` when the run was killed at its deadline or
/// by shutdown. [`PythonRun::stderr`] is the redacted stderr of the events
/// that ran. A wait or read failure is `BD_CACHE.STORE_FAILED` and keeps the
/// source. A held lease is `BD_CACHE.TICK_IN_FLIGHT` with that holder.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when the child cannot be spawned, read, or waited,
/// the cache file is untrusted, or the stop reply does not continue.
///
/// The minted id is written to the python row's run record before the
/// interpreter runs, and closed when this call returns. `schedule show`
/// reads that record.
pub async fn run(
    store: &SqliteStore,
    cache_path: &Path,
    payload: &PythonPayload,
    timeout: Duration,
) -> Result<PythonRun, CacheError> {
    let clock = SystemClock;
    let run_id = new_run_id(clock.now_utc().unix().saturating_mul(1000));
    record_python_run(store, &run_id, None);
    let result = async {
        let repo_root = cache_path.parent().unwrap_or(Path::new("."));
        let tick_payload = payload.run_payload(&run_id, cache_path, repo_root);
        let deadline = clock
            .now_utc()
            .unix()
            .saturating_add(i64::try_from(timeout.as_secs()).unwrap_or(0));
        let deadline_text = sc_beads::Timestamp::from_unix(deadline)
            .unwrap_or_else(|_| clock.now_utc())
            .as_str()
            .to_owned();
        TrustedCacheFile::check(cache_path).map_err(|error| {
            CacheError::store_failed("trust the cache file before cron.stop", error)
        })?;
        let redactor = Redactor::of(payload.env().names());
        let (stop, stop_err) = spawn_event(
            payload,
            cache_path,
            "cron.stop",
            &Value::Null,
            &deadline_text,
            timeout,
            &run_id,
        )
        .await?;
        let Some(stop) = stop else {
            return Ok(PythonRun {
                run_id: run_id.clone(),
                status: None,
                stderr: redactor.stderr(&stop_err),
            });
        };
        if !stop.success() {
            return Ok(PythonRun {
                run_id: run_id.clone(),
                status: Some(stop),
                stderr: redactor.stderr(&stop_err),
            });
        }
        let backend = BdCli::new_with_clock("bd", std::sync::Arc::new(ProjectLocks::new()), {
            let clock: std::sync::Arc<dyn Clock> = std::sync::Arc::new(SystemClock);
            clock
        });
        let clock: std::sync::Arc<dyn Clock> = std::sync::Arc::new(SystemClock);
        let cache = Cache::new(
            bd_cache_model::CacheConfig::new(ProjectRef::local(None), Vec::new()),
            store.clone(),
            FlockDrainLock::for_cache_file(cache_path),
            backend,
            std::sync::Arc::clone(&clock),
        )
        .map_err(|error| {
            CacheError::store_failed("open the cache for the python tick lease", error)
        })?;
        let shared = std::sync::Arc::new(std::sync::Mutex::new(cache));
        let shared_for_take = std::sync::Arc::clone(&shared);
        let run_for_take = run_id.clone();
        let lease = tokio::task::spawn_blocking(move || {
            let clock = SystemClock;
            let mut guard = shared_for_take.lock().map_err(|error| {
                CacheError::store_failed(
                    "the cache mutex was poisoned by a panic in an earlier run; restart the process",
                    PoisonedMutex(error.to_string()),
                )
            })?;
            match TickLease::take(
                &shared_for_take,
                &mut guard,
                run_for_take,
                Deadline::after(&clock, timeout),
                std::process::id(),
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            )? {
                LeaseTaken::Taken(lease) => Ok(lease),
                LeaseTaken::Held(holder) => Err(CacheError::TickInFlight {
                    detail: format!(
                        "BD_CACHE.TICK_IN_FLIGHT run_id={} the python sync row {} is already running",
                        holder.run_id,
                        SyncRow::Python.as_str()
                    ),
                    holder,
                }),
            }
        })
        .await
        .map_err(|error| CacheError::store_failed("take the python tick lease", error))??;
        TrustedCacheFile::check(cache_path).map_err(|error| {
            CacheError::store_failed("trust the cache file before cron.tick", error)
        })?;
        let tick = spawn_event(
            payload,
            cache_path,
            "cron.tick",
            &tick_payload,
            &deadline_text,
            timeout,
            &run_id,
        )
        .await;
        tokio::task::spawn_blocking(move || drop(lease))
            .await
            .map_err(|error| CacheError::store_failed("release the python tick lease", error))?;
        let (status, tick_err) = tick?;
        Ok(PythonRun {
            run_id: run_id.clone(),
            status,
            stderr: redactor.stderr(&format!("{stop_err}{tick_err}")),
        })
    }
    .await;
    let end = match &result {
        Ok(run) if run.status.is_some_and(|status| status.success()) => SyncRunEnd::Ok,
        _ => SyncRunEnd::Failed,
    };
    record_python_run(store, &run_id, Some(end));
    result
}

/// Writes the python row's run record. A failed write is logged: the
/// invocation still returns its id, and only `schedule show` is then behind.
fn record_python_run(store: &SqliteStore, run_id: &bd_cache_model::RunId, end: Option<SyncRunEnd>) {
    let mut store = store.clone();
    let at = SystemClock.now_utc();
    let row = SyncRow::Python.as_str();
    let written = match end {
        None => store.sync_run_started(row, run_id, &at).map(|_| ()),
        Some(end) => store.sync_run_finished(row, run_id, &at, end).map(|_| ()),
    };
    if let Err(error) = written {
        tracing::warn!(
            row,
            run_id = %run_id,
            code = error.code(),
            detail = error.detail(),
            "the python sync row's run record was not written"
        );
    }
}

async fn spawn_event(
    payload: &PythonPayload,
    cache_path: &Path,
    event: &str,
    body: &Value,
    deadline: &str,
    timeout: Duration,
    run_id: &bd_cache_model::RunId,
) -> Result<(Option<ExitStatus>, String), CacheError> {
    let cwd = TempCwd::new().map_err(|error| {
        CacheError::store_failed("create the python sync working directory", error)
    })?;
    let input = serde_json::to_vec(&json!({
        "protocol": HOOK_PROTOCOL,
        "event": event,
        "schedule": SyncRow::Python.as_str(),
        "payload": body,
        "deadline": deadline,
    }))
    .map_err(|error| CacheError::store_failed("encode the python hook event", error))?;
    let mut set = vec![(
        OsString::from("BD_CACHE_PATH"),
        cache_path.as_os_str().to_owned(),
    )];
    if let Some(dir) = payload.beads_dir() {
        set.push((OsString::from("BEADS_DIR"), dir.as_os_str().to_owned()));
    }
    if let Some(socket) = std::env::var_os("BD_CACHE_SOCKET") {
        set.push((OsString::from("BD_CACHE_SOCKET"), socket));
    }
    let spec = ChildSpec {
        program: payload.interpreter().path(),
        args: vec![
            OsString::from("-I"),
            OsString::from("-m"),
            OsString::from(payload.interpreter().module()),
        ],
        cwd: cwd.path(),
        input: &input,
        env: payload.env().child_env(set),
    };
    // Read past 8 KiB so redaction runs on the whole stream, then the reply
    // cut (not this pipe cap) is what makes stderr 8 KiB.
    let captured = supervise(&spec, super::hook::MAX_HOOK_PIPE_BYTES, until_stop(timeout))
        .await
        .map_err(|error| CacheError::store_failed("run the python sync row", error))?;
    if event == "cron.stop" && captured.status.is_some_and(|status| status.success()) {
        continue_reply(&captured.stdout.bytes, run_id)?;
    }
    Ok((
        captured.status,
        String::from_utf8_lossy(&captured.stderr.bytes).into_owned(),
    ))
}

/// Completes at `timeout`, or sooner when this process was asked to stop.
fn until_stop(timeout: Duration) -> impl Future<Output = ()> {
    let deadline = tokio::time::sleep(timeout);
    async move {
        tokio::pin!(deadline);
        loop {
            if sc_bd_cli::shutdown::requested().is_some() {
                return;
            }
            tokio::select! {
                () = &mut deadline => return,
                () = tokio::time::sleep(Duration::from_millis(20)) => {}
            }
        }
    }
}

fn continue_reply(stdout: &[u8], run_id: &bd_cache_model::RunId) -> Result<(), CacheError> {
    let reply: HookReply = serde_json::from_slice(stdout)
        .map_err(|error| CacheError::store_failed("read the python cron.stop reply", error))?;
    if reply.action == "continue" {
        return Ok(());
    }
    Err(CacheError::TickRunFailed {
        detail: format!("the python cron.stop reply was {}", reply.action),
        row: SyncRow::Python.as_str().to_owned(),
        run_id: run_id.clone(),
        reason: TickRunReason::Exit,
        exit_status: Some(1),
        stderr: reply.action,
        restored: None,
    })
}

#[derive(serde::Deserialize)]
struct HookReply {
    action: String,
}

#[derive(Debug)]
struct PoisonedMutex(String);

impl std::fmt::Display for PoisonedMutex {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PoisonedMutex {}
