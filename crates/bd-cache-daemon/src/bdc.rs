//! `POST /ops/bdc`: the daemon decodes the original request JSON.
//!
//! The body is `{command, request, settings}`. `request` is the JSON the CLI
//! built, not a decoded [`bd_cache_api::Request`]. This module calls
//! [`bd_cache_api::decode`]. `cache cron run` uses the built-in sync job.
//! The other front-end verbs call [`bd_cache_sync::front_end::execute`]. Every
//! other request calls [`bd_cache_sync::health::execute_api`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::Json;
use axum::extract::State;
use bd_cache::Cache;
use bd_cache_api::{ApiError, CacheFacts, Command, Request, decode, execute, execute_health};
use bd_cache_model::BUILTIN_ROW;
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
    cancel: CancellationToken,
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
}

#[derive(Debug, Deserialize, Default)]
struct Overlay {
    #[serde(default)]
    cache_path: Option<PathBuf>,
    #[serde(default)]
    scopes: Option<Vec<String>>,
    #[serde(default)]
    call_timeout_s: Option<u64>,
    #[serde(default)]
    miss_fill_timeout_ms: Option<u64>,
    #[serde(default)]
    max_attempts: Option<u32>,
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
    apply_overlay(&mut loaded, repo)?;
    let bd = std::env::var("BD_CACHE_BD").unwrap_or_else(|_| "bd".to_owned());
    Ok(Prepared {
        cache_path: loaded.cache_path.clone(),
        loaded,
        repo: repo.to_path_buf(),
        bd,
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
                "BD_CACHE.STORE_FAILED",
                error.to_string(),
                "the daemon could not adopt the open cache file",
            )
        })?;
    let repo = path_utf8(&prepared.repo)?;
    let project = ProjectRef::local(Some(repo.clone()));
    let cache = Cache::new(
        prepared.loaded.config.cache_config(project),
        store,
        FlockDrainLock::for_cache_file(&prepared.cache_path),
        backend,
        clock,
    )
    .map_err(|error| {
        stores_failed(
            "BD_CACHE.STORE_FAILED",
            error.to_string(),
            "the daemon could not open the cache",
        )
    })?;
    record_schedule_version(&prepared.cache_path).map_err(|error| {
        stores_failed(
            "BD_CACHE.STORE_FAILED",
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
            cancel,
        }),
    })
}

/// The `/ops/bdc` route.
#[must_use]
pub fn router(state: BdcState) -> OpenApiRouter {
    OpenApiRouter::new()
        .route("/ops/bdc", axum::routing::post(bdc_route))
        .with_state(state)
}

async fn bdc_route(State(state): State<BdcState>, body: Json<Body>) -> Json<Envelope<Value>> {
    Json(match handle(&state, body.0).await {
        Ok(data) => Envelope::success(data),
        Err(error) => Envelope::failure(op_error(&error)),
    })
}

async fn handle(state: &BdcState, body: Body) -> Result<Value, ApiError> {
    identity_drift(state)?;
    ensure_schedule_version(&state.inner.cache_path)?;
    let _settings = body.settings;
    let command = Command::parse(&body.command)
        .ok_or_else(|| ApiError::usage(format!("unknown command {}", body.command), &[]))?;
    let decoded = decode(command, &body.request)?;
    dispatch(state, command, &decoded, body.client_pid).await
}

async fn dispatch(
    state: &BdcState,
    command: Command,
    decoded: &Request,
    client_pid: Option<u32>,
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
        trigger_named(state, "bd-cache.sync.python").await?;
        return Ok(shown);
    }
    if let Request::CacheTick(_) = decoded {
        return tick(state, client_pid).await;
    }
    if command.is_front_end() {
        return front_end::execute(
            &state.inner.db,
            &state.inner.cron,
            &state.inner.cache_path,
            decoded,
        )
        .await;
    }
    if let Request::CacheHealth(health) = decoded {
        let sync = health::sync_facts(&state.inner.cron).await;
        let health = *health;
        let cache = Arc::clone(&state.inner.cache);
        return tokio::task::spawn_blocking(move || {
            let mut cache = cache.lock().unwrap_or_else(|error| error.into_inner());
            execute_health(&mut *cache, health, sync).map(|data| data.to_json())
        })
        .await
        .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))?;
    }
    let decoded = decoded.clone();
    let facts = state.inner.facts.clone();
    let cache = Arc::clone(&state.inner.cache);
    tokio::task::spawn_blocking(move || {
        let mut cache = cache.lock().unwrap_or_else(|error| error.into_inner());
        execute(&mut *cache, &decoded, &facts).map(|data| data.to_json())
    })
    .await
    .map_err(|error| ApiError::internal(format!("the cache task did not finish: {error}")))?
}

async fn tick(state: &BdcState, client_pid: Option<u32>) -> Result<Value, ApiError> {
    let payload = builtin_payload(state).await?;
    let gone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut ctx =
        bd_cache_sync::run::RunContext::on_demand(&state.inner.files, state.inner.stop.clone());
    ctx.holder_pid = client_pid.unwrap_or_else(std::process::id);
    ctx.client_gone = std::sync::Arc::clone(&gone);
    // Dropped when the client disconnects, including `kill -9` of `bdc`.
    // The blocking tick keeps running and leaves the lease until it expires.
    let _leave = ClientGone(gone);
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
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    let mut ran = Vec::new();
    for row in rows.into_iter().filter(|row| row.enabled) {
        let name = row.name.clone();
        match state.inner.cron.trigger(&row.id).await {
            Ok(_) => ran.push(json!({"row": name, "outcome": "ok"})),
            Err(error) if format!("{error:?}").contains("already running") => {
                ran.push(json!({"row": name, "outcome": "skipped"}));
            }
            Err(error) => return Err(tick_failed(&name, format!("{error:?}"))),
        }
    }
    Ok(json!({"once": true, "ran": ran}))
}

/// Holds the request open. Dropping it (the client closed the socket) cancels
/// the scheduler, which kills the in-flight hook and script trees.
async fn cron_until_disconnect(state: &BdcState) -> Result<Value, ApiError> {
    let cancel = state.inner.cancel.clone();
    let cron = state.inner.cron.clone();
    let _guard = CancelOnDrop {
        cancel: cancel.clone(),
        cache_path: state.inner.cache_path.clone(),
    };
    let _ = cron.run(cancel).await;
    Ok(json!({
        "once": false,
        "stopped": true,
        "drained": true,
        "idle": true,
    }))
}

struct CancelOnDrop {
    cancel: CancellationToken,
    cache_path: std::path::PathBuf,
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.cancel.cancel();
        // The cron-run socket is gone. The job's own drop can miss the row
        // while its thread is still inside `bd`, so delete it here.
        if let Ok(conn) = rusqlite::Connection::open(&self.cache_path) {
            let _ = conn.busy_timeout(std::time::Duration::from_secs(2));
            let _ = conn.execute("DELETE FROM tick_lease WHERE id = 1", []);
        }
    }
}

/// Sets the flag when the tick request is dropped.
struct ClientGone(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for ClientGone {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

async fn trigger_named(state: &BdcState, name: &str) -> Result<(), ApiError> {
    let rows = state.inner.cron.list().await.map_err(cron_api)?;
    let Some(row) = rows.into_iter().find(|row| row.name == name && row.enabled) else {
        return Ok(());
    };
    let triggered = state.inner.cron.trigger(&row.id).await;
    if sc_bd_cli::shutdown::requested().is_some() {
        let restored = bd_cache_sync::schedules::use_builtin(&state.inner.db)
            .await
            .is_ok();
        return Err(signal_stopped(name, restored));
    }
    match triggered {
        Ok(_) => Ok(()),
        // A row that is already running is `TICK_IN_FLIGHT`, including when
        // the python job reports that as its invoke message.
        Err(sc_cron::CronError::Invoke(error)) if error.message.contains("already running") => {
            Err(tick_failed(name, error.message))
        }
        // The row's own timeout kills the tree and restores the built-in row.
        Err(sc_cron::CronError::Invoke(error)) if error.kind == sc_invoke::ErrorKind::TimedOut => {
            let restored = bd_cache_sync::schedules::use_builtin(&state.inner.db)
                .await
                .is_ok();
            Err(tick_timed_out(name, error.message, restored))
        }
        Err(sc_cron::CronError::Invoke(error)) => Err(tick_output(name, error.message)),
        Err(error) => Err(tick_failed(name, format!("{error:?}"))),
    }
}

/// A sync row killed at its deadline, as `TICK_RUN_FAILED` (`timeout`).
fn tick_timed_out(row: &str, stderr: String, restored: bool) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: stderr.clone(),
        row: row.to_owned(),
        run_id: bd_cache_sync::lease::new_run_id(0),
        reason: bd_cache_model::TickRunReason::Timeout,
        exit_status: None,
        stderr,
        restored: Some(restored),
    })
}

/// A sync row's own stderr, already redacted, as `TICK_RUN_FAILED`.
fn tick_output(row: &str, stderr: String) -> ApiError {
    let run_id = bd_cache_sync::lease::new_run_id(0);
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: stderr.clone(),
        row: row.to_owned(),
        run_id,
        reason: bd_cache_model::TickRunReason::Exit,
        exit_status: Some(1),
        stderr,
        restored: None,
    })
}

/// `sc_cron_schedule_version` this daemon serves. A file that names another
/// value is `STORE_FAILED` before the command does any work.
const SCHEDULE_VERSION: &str = "2";

fn record_schedule_version(path: &Path) -> Result<(), rusqlite::Error> {
    let conn = rusqlite::Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('sc_cron_schedule_version', ?1)
         ON CONFLICT(key) DO NOTHING",
        [SCHEDULE_VERSION],
    )?;
    Ok(())
}

fn ensure_schedule_version(path: &Path) -> Result<(), ApiError> {
    let conn =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| {
                ApiError::from(bd_cache_model::CacheError::store_failed(
                    "read sc_cron_schedule_version",
                    error,
                ))
            })?;
    let found = match conn.query_row(
        "SELECT value FROM meta WHERE key = 'sc_cron_schedule_version'",
        [],
        |row| row.get::<_, String>(0),
    ) {
        Ok(value) => Some(value),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(error) => {
            return Err(ApiError::from(bd_cache_model::CacheError::store_failed(
                "read sc_cron_schedule_version",
                error,
            )));
        }
    };
    if found.as_deref() == Some(SCHEDULE_VERSION) {
        return Ok(());
    }
    let found = found.as_deref().unwrap_or("absent");
    Err(ApiError::from(bd_cache_model::CacheError::store_failed(
        format!("sc_cron_schedule_version is {found}, this code serves version {SCHEDULE_VERSION}"),
        std::io::Error::other("sc_cron_schedule version mismatch"),
    )))
}

fn signal_stopped(row: &str, restored: bool) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail: format!("the sync row {row} was stopped by a signal"),
        row: row.to_owned(),
        run_id: bd_cache_sync::lease::new_run_id(0),
        reason: bd_cache_model::TickRunReason::Signal,
        exit_status: None,
        stderr: String::new(),
        restored: Some(restored),
    })
}

fn cron_api(error: sc_cron::CronError) -> ApiError {
    ApiError::from(bd_cache_model::CacheError::store_failed(
        "list schedules",
        bd_cache_sync::schedules::cron_failure(error),
    ))
}

fn tick_failed(row: &str, detail: String) -> ApiError {
    let run_id = bd_cache_sync::lease::new_run_id(0);
    if detail.contains("already running") {
        let expires_at = sc_beads::Timestamp::parse("2099-01-01T00:00:00Z")
            .unwrap_or_else(|_| sc_beads::SystemClock.now_utc());
        return ApiError::from(bd_cache_model::CacheError::TickInFlight {
            detail,
            holder: bd_cache_model::LeaseHolder {
                run_id,
                pid: std::process::id(),
                host: "localhost".to_owned(),
                expires_at,
            },
        });
    }
    ApiError::from(bd_cache_model::CacheError::TickRunFailed {
        detail,
        row: row.to_owned(),
        run_id,
        reason: bd_cache_model::TickRunReason::Exit,
        exit_status: Some(1),
        stderr: String::new(),
        restored: None,
    })
}

async fn builtin_payload(state: &BdcState) -> Result<BuiltinPayload, ApiError> {
    let rows = state.inner.cron.list().await.map_err(|error| {
        ApiError::from(bd_cache_model::CacheError::store_failed(
            "list schedules",
            bd_cache_sync::schedules::cron_failure(error),
        ))
    })?;
    let builtin = rows.into_iter().find(|row| row.name == BUILTIN_ROW);
    let Some(row) = builtin else {
        return Ok(BuiltinPayload::default());
    };
    match SyncPayload::decode(&row.job.spec).map_err(ApiError::from)? {
        SyncPayload::Builtin(payload) => Ok(payload),
        SyncPayload::Python(_) => Ok(BuiltinPayload::default()),
    }
}

fn apply_overlay(loaded: &mut LoadedBeads, repo: &Path) -> Result<(), sc_runtime::RuntimeError> {
    let Some(raw) = std::env::var("BD_CACHE_SETTINGS").ok() else {
        return Ok(());
    };
    if raw.trim().is_empty() {
        return Ok(());
    }
    let overlay: Overlay = serde_json::from_str(&raw).map_err(|error| {
        stores_failed(
            "BD_CACHE.CONFIG_INVALID",
            error.to_string(),
            "BD_CACHE_SETTINGS must be the CLI's JSON overlay",
        )
    })?;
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
    loaded
        .config
        .configured_scopes()
        .map(|_| ())
        .map_err(|error| {
            stores_failed(
                "BD_CACHE.CONFIG_INVALID",
                error.to_string(),
                "fix the scope named by the CLI overlay",
            )
        })
}

/// A metadata.json that no longer names the project this daemon opened is
/// `WRONG_DATABASE`. The open file is not rewritten (REQ-BDC-0104).
fn identity_drift(state: &BdcState) -> Result<(), ApiError> {
    let facts = &state.inner.facts;
    let Some(beads) = &facts.beads_dir else {
        return Ok(());
    };
    let text = match std::fs::read_to_string(Path::new(beads).join("metadata.json")) {
        Ok(text) => text,
        Err(_) => return Ok(()),
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Ok(());
    };
    let project = value
        .get("project_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    let database = value
        .get("dolt_database")
        .and_then(Value::as_str)
        .unwrap_or("");
    if project == facts.project_id && database == facts.database {
        return Ok(());
    }
    Err(ApiError::from(bd_cache_model::CacheError::WrongDatabase {
        detail: format!("project {project}, file {}", facts.project_id),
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
            "BD_CACHE.CONFIG_INVALID",
            error.to_string(),
            "fix BEADS_DIR or unset it",
        )
    })?;
    Ok(bd_cache_store::beads_dir(repo, override_dir.as_ref()))
}

fn beads_failed(error: BeadsLoadError) -> sc_runtime::RuntimeError {
    let (code, remediation) = match &error {
        BeadsLoadError::Identity(_) | BeadsLoadError::BeadsDir(_) => (
            "BD_CACHE.NO_DATABASE",
            "run from the beads repository root (or set BEADS_DIR) after bd init",
        ),
        BeadsLoadError::Config(_) | BeadsLoadError::Toml { .. } => (
            "BD_CACHE.CONFIG_INVALID",
            "fix .beads/bd-cache.toml or metadata.json",
        ),
    };
    stores_failed(code, error.to_string(), remediation)
}

fn stores_failed(
    code: &'static str,
    message: impl Into<String>,
    remediation: impl Into<String>,
) -> sc_runtime::RuntimeError {
    sc_runtime::RuntimeError::stores_failed(code, message, remediation, None)
}

fn path_utf8(path: &Path) -> Result<String, sc_runtime::RuntimeError> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        stores_failed(
            "BD_CACHE.CONFIG_INVALID",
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
