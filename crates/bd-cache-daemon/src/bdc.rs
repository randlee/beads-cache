//! `POST /ops/bdc`: the daemon decodes the original request JSON.
//!
//! The body is `{command, request, settings}`. `request` is the JSON the CLI
//! built, not a decoded [`bd_cache_api::Request`]. This module calls
//! [`bd_cache_api::decode`]. `cache cron run` uses the built-in sync job.
//! The other front-end verbs call [`bd_cache_sync::front_end::execute`]. Every
//! other request calls [`bd_cache_sync::health::execute_api`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::Json;
use axum::extract::{DefaultBodyLimit, State};
use bd_cache::Cache;
use bd_cache_api::{
    ApiError, CacheFacts, Command, DaemonCode, Request, SettingsOverlay, decode, execute,
    execute_health,
};
use bd_cache_model::SyncRow;
use bd_cache_store::{FlockDrainLock, SCHEMA_VERSION, SqliteStore};
use sc_bd_cli::{BdCli, ProjectLocks};
use sc_beads::{Clock, ProjectRef, SystemClock, Timestamp};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_cron::Cron;
use sc_observability_types::ErrorCode;
use sc_runtime_db_sqlite::SharedDb;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;
use utoipa_axum::router::OpenApiRouter;

use crate::beads_files::{BeadsLoadError, LoadedBeads};
use bd_cache_sync::control::StopFlag;
use bd_cache_sync::job::SyncFiles;
use bd_cache_sync::payload::{BuiltinPayload, SyncPayload};
use bd_cache_sync::run::{SharedCache, run_builtin};
use bd_cache_sync::{front_end, health, lease};

/// One daemon's cache, schedules, and stop flags.
#[derive(Clone)]
pub struct BdcState {
    inner: Arc<Inner>,
}

struct Inner {
    cron: Cron<SharedDb>,
    db: SharedDb,
    cache: SharedCache<SqliteStore, FlockDrainLock, BdCli>,
    cache_path: PathBuf,
    files: SyncFiles,
    facts: CacheFacts,
    stop: StopFlag,
    /// Kill flag of the on-demand tick in flight. A client that caught
    /// Ctrl-C sets it; the process-wide `stop` is left alone.
    tick_kill: std::sync::Mutex<Option<StopFlag>>,
    cancel: CancellationToken,
    /// `cache cron run` without `--once` starts the scheduler once, on a
    /// task that is not the request handler.
    scheduler_started: AtomicBool,
    /// Rows disabled for `cron run`'s grace period. Restored when the
    /// scheduler task ends, so a signal does not leave the table disabled.
    held_rows: Arc<Mutex<Vec<sc_cron::ScheduleId>>>,
}

/// What [`prepare`] resolved from the beads files and `BD_CACHE_SETTINGS`.
pub struct Prepared {
    /// The cache file to open.
    pub cache_path: PathBuf,
    /// The loaded beads files after the CLI overlay.
    pub loaded: LoadedBeads,
    /// The repository root.
    pub repo: PathBuf,
    /// `--bd` / `BD_CACHE_BD`, or `bd`.
    pub bd: String,
    /// A sub-second per-call cap from the Python overlay. The file's
    /// `call_timeout_s` is whole seconds; this replaces the duration.
    pub call_timeout: Option<std::time::Duration>,
    /// Directory `bd` runs in. Defaults to the repository.
    pub project_dir: PathBuf,
}

fn clock_run_id() -> bd_cache_model::RunId {
    lease::new_run_id(SystemClock.now_utc().unix().saturating_mul(1000))
}

#[derive(Debug, Deserialize)]
struct Body {
    command: String,
    request: Value,
    #[serde(default)]
    settings: Value,
    /// The `bdc` process that posted this request. The tick lease records it
    /// so a second process can name the holder (REQ-BDC-0722).
    #[serde(default)]
    client_pid: Option<u32>,
}

/// Loads the beads files for `repo` and applies `BD_CACHE_SETTINGS`.
///
/// # Errors
///
/// A beads file the daemon cannot use, or a repository path that is not UTF-8.
pub fn prepare(repo: &Path) -> Result<Prepared, sc_runtime::RuntimeError> {
    let mut loaded = crate::beads_files::load(repo).map_err(beads_failed)?;
    let call_timeout = apply_overlay(&mut loaded, repo)?;
    let bd = std::env::var("BD_CACHE_BD").unwrap_or_else(|_| "bd".to_owned());
    let project_dir = std::env::var("BD_CACHE_PROJECT_DIR")
        .ok()
        .filter(|text| !text.is_empty())
        .map_or_else(|| repo.to_path_buf(), PathBuf::from);
    Ok(Prepared {
        cache_path: loaded.cache_path.clone(),
        loaded,
        repo: repo.to_path_buf(),
        bd,
        call_timeout,
        project_dir,
    })
}

/// Builds the route state on the stores and scheduler the daemon just opened.
///
/// # Errors
///
/// The cache cannot be adopted or its scopes cannot be written.
pub fn build(
    db: SharedDb,
    cron: Cron<SharedDb>,
    prepared: Prepared,
    cancel: CancellationToken,
) -> Result<BdcState, sc_runtime::RuntimeError> {
    let clock = cache_clock();
    let backend = BdCli::new_with_clock(
        &prepared.bd,
        Arc::new(ProjectLocks::new()),
        Arc::clone(&clock),
    );
    let store =
        SqliteStore::from_shared(prepared.cache_path.clone(), db.clone()).map_err(|error| {
            stores_failed(
                DaemonCode::StoreFailed,
                error.to_string(),
                "the daemon could not adopt the open cache file",
            )
        })?;
    let repo = path_utf8(&prepared.repo)?;
    let project_dir = path_utf8(&prepared.project_dir)?;
    let project = ProjectRef::local(Some(project_dir));
    let mut cache_config = prepared.loaded.config.cache_config(project);
    if let Some(timeout) = prepared.call_timeout {
        cache_config.call_timeout = timeout;
    }
    let cache = Cache::new(
        cache_config,
        store,
        FlockDrainLock::for_cache_file(&prepared.cache_path),
        backend,
        clock,
    )
    .map_err(|error| {
        stores_failed(
            DaemonCode::StoreFailed,
            error.to_string(),
            "the daemon could not open the cache",
        )
    })?;
    db.apply_schema(
        "INSERT INTO meta(key, value) VALUES ('sc_cron_schedule_version', '2')
         ON CONFLICT(key) DO NOTHING",
    )
    .map_err(|error| {
        stores_failed(
            DaemonCode::StoreFailed,
            error.to_string(),
            "the daemon could not record the schedule version",
        )
    })?;
    let beads = beads_directory(&prepared.repo)?;
    let facts = CacheFacts {
        cache_path: path_utf8(&prepared.cache_path)?,
        store_schema_version: i64::from(SCHEMA_VERSION),
        database: prepared.loaded.identity.dolt_database.as_str().to_owned(),
        project_id: prepared.loaded.identity.project_id.as_str().to_owned(),
        beads_dir: Some(path_utf8(&beads)?),
        repo_root: Some(repo),
    };
    let files = SyncFiles {
        cache_path: prepared.cache_path.clone(),
        beads_dir: Some(beads),
        repo_root: prepared.repo,
    };
    Ok(BdcState {
        inner: Arc::new(Inner {
            cron,
            db,
            cache: Arc::new(Mutex::new(cache)),
            cache_path: prepared.cache_path,
            files,
            facts,
            stop: StopFlag::new(),
            tick_kill: std::sync::Mutex::new(None),
            cancel,
            scheduler_started: AtomicBool::new(false),
            held_rows: Arc::new(Mutex::new(Vec::new())),
        }),
    })
}

/// The `/ops/bdc` route.
#[must_use]
pub fn router(state: BdcState) -> OpenApiRouter {
    OpenApiRouter::new()
        .route("/ops/bdc", axum::routing::post(bdc_route))
        .layer(DefaultBodyLimit::max(2 * bd_cache_model::MAX_INGEST_BYTES))
        .with_state(state)
}

async fn bdc_route(State(state): State<BdcState>, body: Json<Body>) -> Json<Envelope<Value>> {
    Json(match handle(&state, body.0).await {
        Ok(data) => Envelope::success(data),
        Err(error) => Envelope::failure(op_error(&error)),
    })
}

async fn handle(state: &BdcState, body: Body) -> Result<Value, ApiError> {
    if body.settings.get("hold_schedules").and_then(Value::as_bool) == Some(true) {
        return hold_schedules(state).await;
    }
    if body.settings.get("abort_tick").and_then(Value::as_bool) == Some(true) {
        if let Some(flag) = state
            .inner
            .tick_kill
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
        {
            flag.stop();
        }
        return Ok(json!({"aborted": true}));
    }
    identity_drift(state).await?;
    refuse_foreign_schedule(&state.inner.db).await?;
    if let Some(scope) = body.settings.get("sync_alert_of").and_then(Value::as_str) {
        return sync_alert_of(state, scope).await;
    }
    if let Some(alert) = body.settings.get("sync_alert") {
        return set_sync_alert(state, alert).await;
    }
    let legacy = body.settings.get("compat").and_then(Value::as_str) == Some("0.1");
    let command = Command::parse(&body.command)
        .ok_or_else(|| ApiError::usage(format!("unknown command {}", body.command), &[]))?;
    let decoded = decode(command, &body.request)?;
    dispatch(state, command, &decoded, body.client_pid, legacy).await
}

async fn dispatch(
    state: &BdcState,
    command: Command,
    decoded: &Request,
    client_pid: Option<u32>,
    legacy: bool,
) -> Result<Value, ApiError> {
    if let Request::CronRun(run) = decoded {
        return if run.once() {
            cron_once(state).await
        } else {
            cron_until_disconnect(state).await
        };
    }
    if let Request::SyncUsePython(_) = decoded {
        let shown = front_end::execute(
            &state.inner.db,
            &state.inner.cron,
            &state.inner.cache_path,
            decoded,
        )
        .await?;
        let _shown = shown;
        return trigger_named(state, SyncRow::Python).await;
    }
    if let Request::CacheTick(_) = decoded {
        return tick(state, client_pid).await;
    }
    if command.is_front_end() {
        let mut value = front_end::execute(
            &state.inner.db,
            &state.inner.cron,
            &state.inner.cache_path,
            decoded,
        )
        .await?;
        if command == Command::ScheduleShow {
            attach_hook_state(state, &mut value).await;
        }
        return Ok(value);
    }
    if let Request::CacheHealth(health) = decoded {
        let sync = health::sync_facts(&state.inner.cron).await;
        let health = *health;
        let cache = Arc::clone(&state.inner.cache);
        return tokio::task::spawn_blocking(move || {
            let mut cache = bd_cache_sync::lock_shared(&cache)?;
            execute_health(&mut *cache, health, sync).map(|data| data.to_json())
        })
        .await
        .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))?;
    }
    let decoded = decoded.clone();
    let facts = state.inner.facts.clone();
    let cache = Arc::clone(&state.inner.cache);
    tokio::task::spawn_blocking(move || {
        let mut cache = bd_cache_sync::lock_shared(&cache)?;
        let run = if legacy {
            bd_cache_api::execute_legacy(&mut *cache, &decoded, &facts)
        } else {
            execute(&mut *cache, &decoded, &facts)
        };
        run.map(|data| data.to_json())
    })
    .await
    .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))?
}

async fn attach_hook_state(state: &BdcState, value: &mut Value) {
    let cache = Arc::clone(&state.inner.cache);
    let read = tokio::task::spawn_blocking(move || {
        let cache = bd_cache_sync::lock_shared(&cache)?;
        let hook = cache.hook_state()?;
        let python = cache.sync_run(SyncRow::Python.as_str())?;
        let builtin = cache.sync_run(SyncRow::Builtin.as_str())?;
        Ok::<_, bd_cache_model::CacheError>((hook, python, builtin))
    })
    .await;
    let Ok(Ok((hook, python, builtin))) = read else {
        return;
    };
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "hook".to_owned(),
            json!({ "consecutive_failures": hook.consecutive_failures }),
        );
    }
    insert_run_id(value, "python", python.as_ref());
    insert_run_id(value, "builtin", builtin.as_ref());
}

/// Puts the row's run id on `schedule show`. sc-cron's schedule has no run id;
/// the cache's run record is the one `schedule show` reports (REQ-BDC-0731).
fn insert_run_id(value: &mut Value, row: &str, run: Option<&bd_cache_model::SyncRun>) {
    let Some(run) = run else {
        return;
    };
    let Some(slot) = value.pointer_mut(&format!("/rows/{row}")) else {
        return;
    };
    let Some(object) = slot.as_object_mut() else {
        return;
    };
    object.insert(
        "run_id".to_owned(),
        Value::String(run.run_id.as_str().to_owned()),
    );
}

/// `cache tick` on a daemon task. Dropping the request does not cancel the
/// task, so the runtime's 30s handler cap cannot kill the hook.
async fn tick(state: &BdcState, client_pid: Option<u32>) -> Result<Value, ApiError> {
    let state = state.clone();
    let leave = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let body_leave = Arc::clone(&leave);
    let body_stop = Arc::clone(&stop);
    let waiting =
        detach_task(async move { tick_body(&state, client_pid, body_leave, body_stop).await });
    // A dropped wait is the handler cap or a dead client. A pid that is already
    // gone keeps the lease (REQ-BDC-0722). A pid that still looks alive is not
    // stopped here: Linux can close the socket before `kill -9` is a zombie,
    // and `stop` would shut the poll off before it recorded that death.
    let mut watch = ClientWatch {
        pid: client_pid,
        leave,
        armed: true,
    };
    let result = waiting.await;
    watch.armed = false;
    result
}

async fn tick_body(
    state: &BdcState,
    client_pid: Option<u32>,
    leave: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) -> Result<Value, ApiError> {
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    if rows
        .iter()
        .any(|row| bd_cache_model::SyncRow::Python.names(&row.name) && row.enabled)
    {
        return Err(ApiError::from(bd_cache_model::CacheError::Precondition {
            detail: "the Python sync row is enabled".into(),
            unmet: std::collections::BTreeMap::new(),
            reason: bd_cache_model::PreconditionReason::PythonSyncEnabled,
            source: None,
        }));
    }
    let payload = builtin_payload(state).await?;
    let mut ctx =
        bd_cache_sync::run::RunContext::on_demand(&state.inner.files, state.inner.stop.clone());
    let kill = StopFlag::new();
    ctx.kill = kill.clone();
    *state
        .inner
        .tick_kill
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(kill);
    let _clear_kill = ClearTickKill(&state.inner.tick_kill);
    ctx.holder_pid = client_pid.unwrap_or_else(std::process::id);
    ctx.lease_db = Some(state.inner.db.clone());
    ctx.client_gone = Arc::clone(&leave);
    // Set when this task ends, not when the handler is dropped. The handler
    // cap must not cancel the tick, and it must not be what decides the
    // client died: a still-alive client finishes and releases the lease.
    let _stop = StopWatch(Arc::clone(&stop));
    if let Some(pid) = client_pid {
        let leave = Arc::clone(&leave);
        let stop = Arc::clone(&stop);
        tokio::spawn(async move {
            loop {
                if client_is_gone(pid) {
                    leave.store(true, Ordering::SeqCst);
                    break;
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        });
    }
    let _leave = ClientGone(leave);
    let reply = run_builtin(
        &state.inner.cache,
        &payload,
        &ctx,
        lease::new_run_id(SystemClock.now_utc().unix().saturating_mul(1000)),
    )
    .await
    .map_err(ApiError::from)?;
    let mut value = serde_json::to_value(&reply).map_err(|error| {
        ApiError::internal(format!("the tick reply could not be encoded: {error}"))
    })?;
    if let Some(object) = value.as_object_mut() {
        object.insert("row".to_owned(), json!(reply.row.as_str()));
    }
    Ok(value)
}

async fn cron_once(state: &BdcState) -> Result<Value, ApiError> {
    let state = state.clone();
    detach_task(async move { cron_once_body(&state).await }).await
}

/// Runs `work` on a task the request handler does not own.
///
/// The handler awaits the result. Cancelling the handler drops that wait and
/// leaves the task running, so a handler cap cannot cancel the work.
async fn detach_task<T>(
    work: impl std::future::Future<Output = Result<T, ApiError>> + Send + 'static,
) -> Result<T, ApiError>
where
    T: Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let _ = tx.send(work.await);
    });
    rx.await
        .map_err(|_| ApiError::internal("the detached task dropped its result"))?
}

async fn cron_once_body(state: &BdcState) -> Result<Value, ApiError> {
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    let mut ran = Vec::new();
    let mut failed = Vec::new();
    for row in rows.into_iter().filter(|row| row.enabled) {
        let name = row.name.clone();
        match state.inner.cron.trigger(&row.id).await {
            Ok(_) => ran.push(json!({"row": name, "outcome": "ok"})),
            Err(error) => match invoke_of(&error) {
                Some(message) if message.starts_with("BD_CACHE.TICK_IN_FLIGHT") => {
                    ran.push(json!({"row": name, "outcome": "skipped"}));
                }
                Some(message) => failed.push(row_failure(&name, &message, &error)),
                None => {
                    let message = cron_text(&error);
                    failed.push(row_failure(&name, &message, &error));
                }
            },
        }
    }
    if failed.is_empty() {
        return Ok(json!({"once": true, "ran": ran}));
    }
    Err(rows_failed(failed))
}

/// Starts the scheduler on a daemon task and returns. The request is not the
/// scheduler's lifetime, so the runtime's 30s handler cap does not cancel it.
async fn cron_until_disconnect(state: &BdcState) -> Result<Value, ApiError> {
    if state
        .inner
        .scheduler_started
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let cron = state.inner.cron.clone();
        let cancel = state.inner.cancel.clone();
        let db = state.inner.db.clone();
        let held = Arc::clone(&state.inner.held_rows);
        tokio::spawn(async move {
            let outcome = cron.run(cancel).await;
            if let Err(error) = &outcome {
                let error = cron_text(error);
                tracing::error!(%error, "the long-lived scheduler stopped");
            }
            restore_held_rows(&cron, &held).await;
            if let Err(error) = clear_tick_lease(&db).await {
                tracing::error!(
                    %error,
                    "the tick lease was not deleted; it stays until expires_at"
                );
            }
        });
    }
    Ok(json!({"once": false, "started": true}))
}

/// Stops the scheduler from starting another run. Rows already in flight keep
/// their bd calls; the scheduler task restores the flags when it ends.
async fn hold_schedules(state: &BdcState) -> Result<Value, ApiError> {
    {
        let held = state
            .inner
            .held_rows
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !held.is_empty() {
            return Ok(json!({"held": true}));
        }
    }
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    for row in rows.into_iter().filter(|row| row.enabled) {
        state
            .inner
            .cron
            .set_enabled(&row.id, false)
            .await
            .map_err(cron_api)?;
        state
            .inner
            .held_rows
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(row.id);
    }
    Ok(json!({"held": true}))
}

/// Puts back the rows [`hold_schedules`] disabled.
async fn restore_held_rows(cron: &sc_cron::Cron<SharedDb>, held: &Mutex<Vec<sc_cron::ScheduleId>>) {
    let ids = std::mem::take(&mut *held.lock().unwrap_or_else(|error| error.into_inner()));
    for id in ids {
        if let Err(error) = cron.set_enabled(&id, true).await {
            let error = cron_text(&error);
            tracing::error!(%error, "a schedule held for shutdown was not re-enabled");
        }
    }
}

/// Clears the on-demand tick's kill flag when the tick returns.
struct ClearTickKill<'a>(&'a std::sync::Mutex<Option<StopFlag>>);

impl Drop for ClearTickKill<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(|error| error.into_inner()) = None;
    }
}

/// Notices a `kill -9` of the client while the detached tick is still running.
///
/// The handler cap drops this wait too. A pid that is already gone keeps the
/// lease until `expires_at`. A pid that still looks alive is left to the poll:
/// `stop` is the tick ending, not a report that the client is alive.
struct ClientWatch {
    pid: Option<u32>,
    leave: Arc<AtomicBool>,
    armed: bool,
}

impl Drop for ClientWatch {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if self.pid.is_some_and(client_is_gone) {
            self.leave.store(true, Ordering::SeqCst);
        }
    }
}

/// Stops the client poll when the tick task ends.
struct StopWatch(Arc<AtomicBool>);

impl Drop for StopWatch {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Whether `pid` has exited. A zombie counts: the process is dead, and its
/// parent may not have reaped it yet (REQ-BDC-0722). On Windows an exit code
/// other than `STILL_ACTIVE` is that same fact. `pid` 0 is not a process, so
/// it is not gone, matching a Unix pid that cannot be represented.
fn client_is_gone(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(raw) = i32::try_from(pid) else {
            return false;
        };
        let Some(process) = rustix::process::Pid::from_raw(raw) else {
            return false;
        };
        match rustix::process::test_kill_process(process) {
            Err(rustix::io::Errno::SRCH) => true,
            Ok(()) => is_zombie(raw),
            Err(_) => false,
        }
    }
    #[cfg(windows)]
    {
        windows_client_is_gone(pid)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

/// `OpenProcess` plus `GetExitCodeProcess`, the same reading as the CLI's
/// recorded-pid check. Access denied means the process exists. Any other
/// open failure, including not found, means the pid is gone.
#[cfg(windows)]
fn windows_client_is_gone(pid: u32) -> bool {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// `GetExitCodeProcess` returns this while the process has not exited.
    const STILL_ACTIVE: u32 = 259;
    /// `OpenProcess` failed because the process exists and this caller may not open it.
    const ERROR_ACCESS_DENIED: i32 = 5;

    // Not a process id. Unix `Pid::from_raw(0)` is `None`, and that path
    // reports the pid as not gone.
    if pid == 0 {
        return false;
    }
    // SAFETY: `OpenProcess` reads no caller memory. A null handle is failure
    // and is not closed. A non-null handle is owned by the `OwnedHandle` below.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        let error = std::io::Error::last_os_error();
        return error.raw_os_error() != Some(ERROR_ACCESS_DENIED);
    }
    // SAFETY: `OpenProcess` just returned this handle and no other owner has it.
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut code = 0u32;
    // SAFETY: `handle` is a live process handle this function owns. `code` is
    // a writable `u32` that outlives the call. A failed query does not prove
    // the process has exited.
    let ok = unsafe { GetExitCodeProcess(handle.as_raw_handle(), &raw mut code) };
    ok != 0 && code != STILL_ACTIVE
}

/// Whether `pid` is a zombie. `kill(pid, 0)` still succeeds for one.
#[cfg(unix)]
fn is_zombie(pid: i32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return false;
        };
        let Some(end) = text.rfind(')') else {
            return false;
        };
        text[end + 1..].split_whitespace().next() == Some("Z")
    }
    #[cfg(target_os = "macos")]
    {
        // `proc_bsdinfo` begins with these two fields. The rest is padding so
        // the buffer is larger than the struct `proc_pidinfo` writes.
        #[repr(C)]
        struct BsdInfo {
            flags: u32,
            status: u32,
            _rest: [u8; 1024],
        }
        unsafe extern "C" {
            fn proc_pidinfo(
                pid: i32,
                flavor: i32,
                arg: u64,
                buffer: *mut std::ffi::c_void,
                buffersize: i32,
            ) -> i32;
        }
        const PROC_PIDTBSDINFO: i32 = 3;
        const SZOMB: u32 = 5;
        let mut info = BsdInfo {
            flags: 0,
            status: 0,
            _rest: [0; 1024],
        };
        // SAFETY: `info` is a valid writable buffer of the size we pass, and
        // `proc_pidinfo` only writes that many bytes of the BSD info struct.
        // A zombie makes the call return 0: the process exists for `kill`
        // but has no BSD info.
        let wrote = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDTBSDINFO,
                0,
                (&raw mut info).cast(),
                std::mem::size_of::<BsdInfo>() as i32,
            )
        };
        wrote <= 0 || info.status == SZOMB
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        false
    }
}

/// Sets the flag when the detached tick task ends without releasing the lease.
struct ClientGone(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for ClientGone {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

async fn trigger_named(state: &BdcState, row_kind: SyncRow) -> Result<Value, ApiError> {
    let name = row_kind.as_str();
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    let Some(row) = rows
        .into_iter()
        .find(|row| row_kind.names(&row.name) && row.enabled)
    else {
        return Ok(Value::Null);
    };
    let triggered = state.inner.cron.trigger(&row.id).await;
    if sc_bd_cli::shutdown::requested().is_some() {
        let detail = match &triggered {
            Err(error) => cron_text(error),
            Ok(_) => String::new(),
        };
        let restored = bd_cache_sync::schedules::use_builtin(&state.inner.db)
            .await
            .is_ok();
        return Err(signal_stopped(name, restored, &detail));
    }
    match triggered {
        Ok(output) => Ok(output.into_iter().next().unwrap_or(Value::Null)),
        Err(sc_cron::CronError::Invoke(error))
            if error.message.starts_with("BD_CACHE.TICK_IN_FLIGHT") =>
        {
            Err(tick_in_flight(state, name, error.message).await)
        }
        Err(sc_cron::CronError::Invoke(error)) if error.kind == sc_invoke::ErrorKind::TimedOut => {
            let restored = bd_cache_sync::schedules::use_builtin(&state.inner.db)
                .await
                .is_ok();
            Err(tick_timed_out(name, error.message, restored))
        }
        Err(sc_cron::CronError::Invoke(error)) => {
            let code = match error.kind {
                sc_invoke::ErrorKind::Exited { code } => code,
                _ => None,
            };
            let restored = bd_cache_sync::schedules::use_builtin(&state.inner.db)
                .await
                .is_ok();
            Err(tick_output(name, error.message, code, restored))
        }
        Err(error) => Err(tick_failed(name, cron_text(&error))),
    }
}

/// A sync row killed at its deadline, as `TICK_RUN_FAILED` (`timeout`).
fn tick_timed_out(row: &str, stderr: String, restored: bool) -> ApiError {
    let (run_id, stderr) = marked_run(&stderr);
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: stderr.clone(),
        row: row.to_owned(),
        run_id,
        reason: bd_cache_model::TickRunReason::Timeout,
        exit_status: None,
        stderr,
        restored: Some(restored),
    })
}

/// A sync row's own stderr, already redacted, as `TICK_RUN_FAILED`.
fn tick_output(row: &str, stderr: String, exit_status: Option<i32>, restored: bool) -> ApiError {
    let (run_id, stderr) = marked_run(&stderr);
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: stderr.clone(),
        row: row.to_owned(),
        run_id,
        reason: bd_cache_model::TickRunReason::Exit,
        exit_status,
        stderr,
        restored: Some(restored),
    })
}

/// The run id stamped after a capped stderr, and that stderr without the stamp.
///
/// The stamp is how a job reports the id it minted. The stored stderr stays the
/// capped text: an 8 KiB stream does not grow by the id.
fn marked_run(message: &str) -> (bd_cache_model::RunId, String) {
    const MARK: &str = " run_id=";
    if let Some(index) = message.rfind(MARK) {
        let id = &message[index + MARK.len()..];
        if !id.chars().any(char::is_whitespace)
            && let Ok(run_id) = bd_cache_model::RunId::new(id.to_owned())
        {
            return (run_id, message[..index].to_owned());
        }
    }
    (run_id_of(message), message.to_owned())
}

/// `sc_cron_schedule_version` this daemon serves. A file that names another
/// value is `STORE_FAILED` before the command does any work.
const SCHEDULE_VERSION: &str = "2";

/// Refuses a command when the cache file names another schedule version.
///
/// The read goes through the shared reader pool. A file another process
/// rewrote is seen on the next command, without opening a second database.
async fn refuse_foreign_schedule(db: &SharedDb) -> Result<(), ApiError> {
    check_schedule_version(db).await.map_err(|error| {
        ApiError::from(bd_cache_model::CacheError::store_failed(
            error.to_string(),
            ScheduleVersionMismatch,
        ))
    })
}

#[derive(Debug)]
struct ScheduleVersionMismatch;

impl std::fmt::Display for ScheduleVersionMismatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("sc_cron_schedule version mismatch")
    }
}

impl std::error::Error for ScheduleVersionMismatch {}

/// Reads the schedule version through the shared reader pool.
pub async fn check_schedule_version(db: &SharedDb) -> Result<(), sc_runtime::RuntimeError> {
    let found = match read_meta(db, "sc_cron_schedule_version").await {
        Ok(value) => value,
        Err(error) => {
            return Err(stores_failed(
                DaemonCode::StoreFailed,
                error,
                "the daemon could not read sc_cron_schedule_version",
            ));
        }
    };
    if found.as_deref() == Some(SCHEDULE_VERSION) {
        return Ok(());
    }
    let found = found.as_deref().unwrap_or("absent");
    Err(stores_failed(
        DaemonCode::StoreFailed,
        format!("sc_cron_schedule_version is {found}, this code serves version {SCHEDULE_VERSION}"),
        "open a cache this daemon's schedule version can serve",
    ))
}

fn signal_stopped(row: &str, restored: bool, detail: &str) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: format!("the sync row {row} was stopped by a signal"),
        row: row.to_owned(),
        run_id: run_id_of(detail),
        reason: bd_cache_model::TickRunReason::Signal,
        exit_status: None,
        stderr: String::new(),
        restored: Some(restored),
    })
}

fn cron_text(error: &sc_cron::CronError) -> String {
    match error {
        sc_cron::CronError::InvalidCron(text) => text.clone(),
        sc_cron::CronError::Invoke(inner) => inner.message.clone(),
        sc_cron::CronError::NotFound(_) => "the schedule row was not found".to_owned(),
        sc_cron::CronError::Storage(error) => error.to_string(),
        sc_cron::CronError::LimitReached { limit } => {
            format!("the schedule limit {limit} is reached")
        }
    }
}

fn cron_api(error: sc_cron::CronError) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::store_failed(
        "list schedules",
        bd_cache_sync::schedules::cron_failure(error),
    ))
}

fn tick_failed(row: &str, detail: String) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: detail.clone(),
        row: row.to_owned(),
        run_id: run_id_of(&detail),
        reason: bd_cache_model::TickRunReason::Exit,
        exit_status: None,
        stderr: detail,
        restored: None,
    })
}

fn invoke_of(error: &sc_cron::CronError) -> Option<&str> {
    match error {
        sc_cron::CronError::Invoke(inner) => Some(inner.message.as_str()),
        _ => None,
    }
}

fn row_failure(name: &str, message: &str, error: &sc_cron::CronError) -> Value {
    let exit_status = match error {
        sc_cron::CronError::Invoke(inner) => match inner.kind {
            sc_invoke::ErrorKind::Exited { code } => code,
            _ => None,
        },
        _ => None,
    };
    let reason = match error {
        sc_cron::CronError::Invoke(inner) if inner.kind == sc_invoke::ErrorKind::TimedOut => {
            "timeout"
        }
        _ => "exit",
    };
    json!({
        "row": name,
        "run_id": run_id_of(message).as_str(),
        "reason": reason,
        "exit_status": exit_status,
        "detail": message,
    })
}

fn rows_failed(rows: Vec<Value>) -> ApiError {
    let first_row = rows
        .first()
        .and_then(|row| row.get("row"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let first_id = rows
        .first()
        .and_then(|row| row.get("run_id"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let run_id = bd_cache_model::RunId::new(first_id.to_owned()).unwrap_or_else(|_| clock_run_id());
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: format!("{} schedule rows failed", rows.len()),
        row: first_row,
        run_id,
        reason: bd_cache_model::TickRunReason::Exit,
        exit_status: None,
        stderr: String::new(),
        restored: None,
    })
    .with_detail("rows", rows)
}

fn run_id_of(message: &str) -> bd_cache_model::RunId {
    let marked = message
        .split_whitespace()
        .find(|word| word.starts_with("run_id="))
        .and_then(|word| word.strip_prefix("run_id="));
    marked
        .and_then(|text| bd_cache_model::RunId::new(text.to_owned()).ok())
        .unwrap_or_else(clock_run_id)
}

async fn tick_in_flight(state: &BdcState, row: &str, detail: String) -> ApiError {
    match read_lease(&state.inner.db).await {
        Ok(Some(holder)) => {
            ApiError::from(bd_cache_model::CacheError::TickInFlight { detail, holder })
        }
        Ok(None) | Err(_) => ApiError::from(bd_cache_model::CacheError::TickRunFailed {
            detail: detail.clone(),
            row: row.to_owned(),
            run_id: run_id_of(&detail),
            reason: bd_cache_model::TickRunReason::Exit,
            exit_status: None,
            stderr: detail,
            restored: None,
        }),
    }
}

async fn builtin_payload(state: &BdcState) -> Result<BuiltinPayload, ApiError> {
    let rows = state.inner.cron.list().await.map_err(|error| {
        ApiError::from(bd_cache_model::CacheError::store_failed(
            "list schedules",
            bd_cache_sync::schedules::cron_failure(error),
        ))
    })?;
    let builtin = rows
        .into_iter()
        .find(|row| SyncRow::Builtin.names(&row.name));
    let Some(row) = builtin else {
        return Ok(BuiltinPayload::default());
    };
    match SyncPayload::decode(&row.job.spec).map_err(ApiError::from)? {
        SyncPayload::Builtin(payload) => Ok(payload),
        SyncPayload::Python(_) => Ok(BuiltinPayload::default()),
    }
}

async fn read_meta(db: &SharedDb, key: &str) -> Result<Option<String>, String> {
    use sc_runtime_db_sqlite::SqlReader;
    use sc_storage::{StorageValue, Transactional};
    let key = key.to_owned();
    let rows = db
        .transaction(move |tx| {
            let key = key.clone();
            Box::pin(async move {
                SqlReader::query(
                    tx,
                    "SELECT value FROM meta WHERE key = ?",
                    &[StorageValue::Text(key)],
                )
                .await
            })
        })
        .await
        .map_err(|error| error.to_string())?;
    Ok(
        match rows.into_iter().next().and_then(|mut row| row.pop()) {
            Some(StorageValue::Text(value)) => Some(value),
            _ => None,
        },
    )
}

async fn clear_tick_lease(db: &SharedDb) -> Result<(), String> {
    use sc_runtime_db_sqlite::SqlWriter;
    use sc_storage::Transactional;
    db.transaction(|tx| {
        Box::pin(
            async move { SqlWriter::execute(tx, "DELETE FROM tick_lease WHERE id = 1", &[]).await },
        )
    })
    .await
    .map(|_| ())
    .map_err(|error| error.to_string())
}

async fn read_lease(db: &SharedDb) -> Result<Option<bd_cache_model::LeaseHolder>, String> {
    use sc_runtime_db_sqlite::SqlReader;
    use sc_storage::{StorageValue, Transactional};
    let rows = db
        .transaction(|tx| {
            Box::pin(async move {
                SqlReader::query(
                    tx,
                    "SELECT run_id, pid, host, expires_at FROM tick_lease WHERE id = 1",
                    &[],
                )
                .await
            })
        })
        .await
        .map_err(|error| error.to_string())?;
    let Some(row) = rows.into_iter().next() else {
        return Ok(None);
    };
    let mut columns = row.into_iter();
    let Some(StorageValue::Text(run_id)) = columns.next() else {
        return Ok(None);
    };
    let Some(StorageValue::Integer(pid)) = columns.next() else {
        return Ok(None);
    };
    let Some(StorageValue::Text(host)) = columns.next() else {
        return Ok(None);
    };
    let Some(StorageValue::Text(expires_at)) = columns.next() else {
        return Ok(None);
    };
    let expires_at = sc_beads::Timestamp::parse(&expires_at).map_err(|error| error.to_string())?;
    if expires_at.unix() <= sc_beads::SystemClock.now_utc().unix() {
        return Ok(None);
    }
    let run_id = bd_cache_model::RunId::new(run_id).map_err(|error| error.to_string())?;
    let pid = u32::try_from(pid).map_err(|error| error.to_string())?;
    Ok(Some(bd_cache_model::LeaseHolder {
        run_id,
        pid,
        host,
        expires_at,
    }))
}

async fn sync_alert_of(state: &BdcState, scope: &str) -> Result<Value, ApiError> {
    let scope = bd_cache_model::ScopeId::new(scope.to_owned())
        .map_err(|error| ApiError::bad_member("scope", error.to_string()))?;
    let cache = Arc::clone(&state.inner.cache);
    let alert = tokio::task::spawn_blocking(move || {
        let cache = bd_cache_sync::lock_shared(&cache)?;
        cache.sync_alert(&scope)
    })
    .await
    .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))??;
    Ok(match alert {
        Some(text) => Value::String(text),
        None => Value::Null,
    })
}

async fn set_sync_alert(state: &BdcState, alert: &Value) -> Result<Value, ApiError> {
    let scope = alert
        .get("scope")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::bad_member("scope", "sync_alert needs a scope"))?;
    let scope = bd_cache_model::ScopeId::new(scope.to_owned())
        .map_err(|error| ApiError::bad_member("scope", error.to_string()))?;
    let cause = match alert.get("cause") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => {
            return Err(ApiError::bad_member(
                "cause",
                "sync_alert cause is a string or null",
            ));
        }
    };
    let cache = Arc::clone(&state.inner.cache);
    tokio::task::spawn_blocking(move || {
        let mut cache = bd_cache_sync::lock_shared(&cache)?;
        cache.set_sync_alert(&scope, cause.as_deref())
    })
    .await
    .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))??;
    Ok(Value::Null)
}

fn apply_overlay(
    loaded: &mut LoadedBeads,
    repo: &Path,
) -> Result<Option<std::time::Duration>, sc_runtime::RuntimeError> {
    let Some(raw) = std::env::var("BD_CACHE_SETTINGS").ok() else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let overlay: SettingsOverlay = serde_json::from_str(&raw).map_err(|error| {
        stores_failed(
            DaemonCode::ConfigInvalid,
            error.to_string(),
            "BD_CACHE_SETTINGS must be the CLI's JSON overlay",
        )
    })?;
    let call_timeout = overlay.call_timeout();
    if let Some(scopes) = overlay.scopes {
        loaded.config.scopes = scopes;
    }
    if let Some(timeout) = overlay.call_timeout_s {
        loaded.config.call_timeout_s = Some(timeout);
    }
    if let Some(timeout) = overlay.miss_fill_timeout_ms {
        loaded.config.miss_fill_timeout_ms = Some(timeout);
    }
    if let Some(attempts) = overlay.max_attempts {
        loaded.config.max_attempts = Some(attempts);
    }
    if let Some(path) = overlay.cache_path {
        loaded.cache_path = if path.is_absolute() {
            path
        } else {
            repo.join(path)
        };
        loaded.config.cache_path = Some(loaded.cache_path.clone());
    }
    loaded.config.validate().map_err(|error| {
        stores_failed(
            DaemonCode::ConfigInvalid,
            error.to_string(),
            "fix the timeout or max_attempts named by the CLI overlay",
        )
    })?;
    loaded
        .config
        .configured_scopes()
        .map(|_| ())
        .map_err(|error| {
            stores_failed(
                DaemonCode::ConfigInvalid,
                error.to_string(),
                "fix the scope named by the CLI overlay",
            )
        })?;
    Ok(call_timeout)
}

/// A metadata.json that no longer names the project this daemon opened is
/// `WRONG_DATABASE`. The open file is not rewritten (REQ-BDC-0104).
async fn identity_drift(state: &BdcState) -> Result<(), ApiError> {
    let facts = state.inner.facts.clone();
    tokio::task::spawn_blocking(move || identity_drift_blocking(&facts))
        .await
        .map_err(|error| {
            ApiError::internal(format!("the identity check did not finish: {error}"))
        })?
}

fn identity_drift_blocking(facts: &CacheFacts) -> Result<(), ApiError> {
    let Some(beads) = &facts.beads_dir else {
        return Ok(());
    };
    let path = Path::new(beads).join("metadata.json");
    let text = match bd_cache_store::read_bounded(&path) {
        Ok(text) => text,
        Err(error) => {
            return Err(ApiError::from(bd_cache_model::CacheError::NoDatabase {
                detail: format!(
                    "metadata.json at {} could not be read: {error}",
                    path.display()
                ),
                source: None,
            }));
        }
    };
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        ApiError::from(bd_cache_model::CacheError::NoDatabase {
            detail: format!("metadata.json at {} is not JSON: {error}", path.display()),
            source: None,
        })
    })?;
    let project = value.get("project_id").and_then(Value::as_str);
    let database = value.get("dolt_database").and_then(Value::as_str);
    let (Some(project), Some(database)) = (project, database) else {
        return Err(ApiError::from(bd_cache_model::CacheError::NoDatabase {
            detail: format!(
                "metadata.json at {} is missing project_id or dolt_database",
                path.display()
            ),
            source: None,
        }));
    };
    if project == facts.project_id && database == facts.database {
        return Ok(());
    }
    Err(ApiError::from(bd_cache_model::CacheError::WrongDatabase {
        detail: format!(
            "metadata.json at {} names project {project}; this daemon opened {}",
            path.display(),
            facts.project_id
        ),
    }))
}

/// The cache clock. A `fake-bd` scenario fixes it at the scenario's `now`
/// so a replay stamps the same instants the fixture names. Production,
/// which does not set that variable, uses the system clock.
fn cache_clock() -> Arc<dyn Clock> {
    scenario_now()
        .map(|now| Arc::new(FixedClock(now)) as Arc<dyn Clock>)
        .unwrap_or_else(|| Arc::new(SystemClock))
}

fn scenario_now() -> Option<Timestamp> {
    let text = std::env::var("BD_CACHE_CLOCK").ok()?;
    Timestamp::parse(text.trim()).ok()
}

struct FixedClock(Timestamp);

impl Clock for FixedClock {
    fn now_utc(&self) -> Timestamp {
        self.0.clone()
    }

    fn now_mono(&self) -> Instant {
        Instant::now()
    }
}

fn beads_directory(repo: &Path) -> Result<PathBuf, sc_runtime::RuntimeError> {
    let override_dir = bd_cache_store::BeadsDirOverride::from_env().map_err(|error| {
        stores_failed(
            DaemonCode::ConfigInvalid,
            error.to_string(),
            "fix BEADS_DIR or unset it",
        )
    })?;
    Ok(bd_cache_store::beads_dir(repo, override_dir.as_ref()))
}

fn beads_failed(error: BeadsLoadError) -> sc_runtime::RuntimeError {
    let (code, remediation) = match &error {
        BeadsLoadError::Identity(_) | BeadsLoadError::BeadsDir(_) => (
            DaemonCode::NoDatabase,
            "run from the beads repository root (or set BEADS_DIR) after bd init",
        ),
        BeadsLoadError::Config(_) | BeadsLoadError::Toml { .. } => (
            DaemonCode::ConfigInvalid,
            "fix .beads/bd-cache.toml or metadata.json",
        ),
    };
    stores_failed(code, error.to_string(), remediation)
}

pub(crate) fn stores_failed(
    code: DaemonCode,
    message: impl Into<String>,
    remediation: impl Into<String>,
) -> sc_runtime::RuntimeError {
    sc_runtime::RuntimeError::stores_failed(code.as_str(), message, remediation, None)
}

fn path_utf8(path: &Path) -> Result<String, sc_runtime::RuntimeError> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        stores_failed(
            DaemonCode::ConfigInvalid,
            format!("{} is not valid UTF-8", path.display()),
            "move the repository to a UTF-8 path",
        )
    })
}

fn op_error(error: &ApiError) -> OpError {
    let kind = match error.kind() {
        bd_cache_api::ErrorKind::InvalidInput => ErrorKind::InvalidInput,
        bd_cache_api::ErrorKind::NotFound => ErrorKind::NotFound,
        bd_cache_api::ErrorKind::Unavailable => ErrorKind::Unavailable,
        bd_cache_api::ErrorKind::Conflict => ErrorKind::Conflict,
        bd_cache_api::ErrorKind::Internal => ErrorKind::Internal,
    };
    let built = OpError::new(kind, ErrorCode::new_owned(error.code()), error.message())
        .with_details(Value::Object(error.details().clone()));
    match error.suggested_action() {
        Some(action) => built.with_suggestion(action),
        None => built,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::detach_task;

    #[tokio::test]
    async fn dropping_the_handler_does_not_cancel_the_detached_task() {
        let finished = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&finished);
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let waiter = detach_task(async move {
            let _ = started_tx.send(());
            tokio::time::sleep(Duration::from_millis(30)).await;
            flag.store(true, Ordering::SeqCst);
            Ok(true)
        });
        let handler = tokio::spawn(waiter);
        let _ = started_rx.await;
        handler.abort();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !finished.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(finished.load(Ordering::SeqCst));
    }

    /// `kill(pid, 0)` still succeeds for a zombie. The lease must treat that
    /// process as gone before its parent reaps it. `Child::kill` can return
    /// before the kernel marks the child a zombie, so this polls without
    /// reaping.
    #[cfg(unix)]
    #[test]
    fn a_killed_unreaped_child_is_gone() {
        let mut child = match std::process::Command::new("/bin/sleep").arg("30").spawn() {
            Ok(child) => child,
            Err(error) => panic!("sleep did not start: {error}"),
        };
        let pid = child.id();
        assert!(child.kill().is_ok(), "the child was not killed");
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !super::client_is_gone(pid) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(super::client_is_gone(pid), "a zombie is gone");
        let _ = child.wait();
        assert!(super::client_is_gone(pid), "a reaped process is gone");
        assert!(!super::client_is_gone(std::process::id()));
    }

    /// `pid` 0 is not a client, and this process has not exited. Neither keeps
    /// a tick lease. This does not open or kill any other process.
    #[test]
    fn this_process_and_pid_zero_are_not_gone() {
        assert!(!super::client_is_gone(0));
        assert!(!super::client_is_gone(std::process::id()));
    }
}
