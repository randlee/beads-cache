//! Application-owned composition for the shared SQLite cron table.

use crate::api_types;
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_cron::{Cron, CronApp, CronError, LogLevel, NewSchedule, Schedule, ScheduleId};
use sc_invoke::{Env, ErrorKind as InvokeErrorKind, InvokeError, Invoker, Invokers, Job};
use sc_runtime_db_sqlite::SharedDb;
use serde::Deserialize;
use serde_json::Value;
use std::future::Future;
use std::num::NonZeroU64;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use utoipa_axum::{router::OpenApiRouter, routes};

const SCHEDULES_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sc_cron_schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, body TEXT NOT NULL);";

/// Cron configuration could not be loaded.
#[derive(Debug)]
pub struct CronOpenError {
    cause: String,
}

impl CronOpenError {
    fn new(cause: impl Into<String>) -> Self {
        Self {
            cause: cause.into(),
        }
    }
}

impl std::fmt::Display for CronOpenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.cause)
    }
}

impl std::error::Error for CronOpenError {}

/// Opened scheduler and the cancellation tree its jobs share.
pub(crate) struct OpenedCron {
    pub(crate) cron: Cron<SharedDb>,
    pub(crate) cancel: CancellationToken,
}

/// Runs an invoker on a child of the scheduler cancellation token.
struct SchedulerInvoker {
    inner: Box<dyn Invoker>,
    parent: CancellationToken,
}

#[async_trait::async_trait]
impl Invoker for SchedulerInvoker {
    fn kind(&self) -> sc_invoke::JobKind {
        self.inner.kind()
    }

    fn validate(&self, spec: &Value) -> Result<(), InvokeError> {
        self.inner.validate(spec)
    }

    async fn invoke(
        &self,
        job: &Job,
        input: &Value,
        env: &Env,
        cancel: CancellationToken,
    ) -> Result<sc_invoke::Output, InvokeError> {
        let linked = self.parent.child_token();
        if cancel.is_cancelled() {
            linked.cancel();
        }
        let mut invocation = std::pin::pin!(self.inner.invoke(job, input, env, linked.clone()));
        // The sync jobs open SQLite on the calling thread. A multi-thread
        // worker may `block_in_place`. A current-thread runtime cannot; tests
        // that use one poll the job directly.
        let polled = std::future::poll_fn(|cx| {
            let multithreaded = tokio::runtime::Handle::try_current()
                .ok()
                .is_some_and(|handle| {
                    handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread
                });
            if multithreaded {
                tokio::task::block_in_place(|| invocation.as_mut().poll(cx))
            } else {
                invocation.as_mut().poll(cx)
            }
        });
        tokio::select! {
            result = polled => result,
            () = self.parent.cancelled() => {
                linked.cancel();
                Err(cancelled_invoke("scheduler cancelled the invocation"))
            }
            () = cancel.cancelled() => {
                linked.cancel();
                Err(cancelled_invoke("request cancelled the invocation"))
            }
        }
    }
}

fn cancelled_invoke(message: &str) -> InvokeError {
    InvokeError {
        kind: InvokeErrorKind::Cancelled,
        message: message.to_owned(),
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    max_schedule_rows: Option<u64>,
    log_level: LogLevel,
    environment: EnvironmentConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_schedule_rows: Some(10),
            log_level: LogLevel::All,
            environment: EnvironmentConfig::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EnvironmentConfig {
    allow_process: Vec<String>,
}

impl Default for EnvironmentConfig {
    fn default() -> Self {
        Self {
            allow_process: vec!["PATH".to_owned(), "HOME".to_owned()],
        }
    }
}

struct App {
    allowed_environment: Vec<String>,
}

#[async_trait::async_trait]
impl CronApp for App {
    fn env(&self, _schedule: &Schedule) -> Result<Env, InvokeError> {
        self.allowed_environment
            .iter()
            .filter_map(|name| std::env::var_os(name).map(|value| (name, value)))
            .map(|(name, value)| {
                value
                    .into_string()
                    .map(|value| (name.clone(), value))
                    .map_err(|_| InvokeError {
                        kind: InvokeErrorKind::InvalidSpec,
                        message: format!("configured environment variable {name} is not Unicode"),
                    })
            })
            .collect()
    }
}

/// Opens the schedule table on the application's SQLite database and builds the invoker registry.
///
/// # Errors
///
/// Returns [`CronOpenError`] when cron configuration is not valid. `0` and JSON
/// `null` for `max_schedule_rows` are rejected. An omitted field keeps the
/// default of 10. Validation runs before the schema statement.
pub(crate) fn open(
    value: &Value,
    database: SharedDb,
    logger: sc_command::observability::SharedCanonicalLog,
    cache_path: std::path::PathBuf,
) -> Result<OpenedCron, CronOpenError> {
    let config = if value.is_null() {
        Config::default()
    } else {
        serde_json::from_value::<Config>(value.clone())
            .map_err(|error| CronOpenError::new(error.to_string()))?
    };
    let limit = schedule_cap(config.max_schedule_rows)?;
    database
        .apply_schema(SCHEDULES_SCHEMA)
        .map_err(|error| CronOpenError::new(error.to_string()))?;

    let cancel = CancellationToken::new();
    let mut invokers = Invokers::new();
    // Monty stays out of this workspace. monty-invoke 0.5 links pyo3 0.29 and
    // bd-cache-py links pyo3 0.30, and Cargo allows only one pyo3.
    let mut invoker_list: Vec<Box<dyn Invoker>> = vec![
        Box::new(sc_invoke::ProcessInvoker),
        Box::new(sc_invoke::PythonInvoker),
    ];
    let store = bd_cache_store::SqliteStore::from_shared(cache_path.clone(), database.clone())
        .map_err(|error| CronOpenError::new(error.to_string()))?;
    invoker_list.extend(crate::sync_job::jobs(store, cache_path));
    for invoker in invoker_list {
        invokers
            .register(Box::new(SchedulerInvoker {
                inner: invoker,
                parent: cancel.clone(),
            }))
            .map_err(|error| CronOpenError::new(error.to_string()))?;
    }
    let cron = Cron::new(
        database,
        Arc::new(invokers),
        Arc::new(App {
            allowed_environment: config.environment.allow_process,
        }),
    )
    .with_log(logger, config.log_level)
    .with_max_schedules(limit);
    Ok(OpenedCron { cron, cancel })
}

fn schedule_cap(value: Option<u64>) -> Result<NonZeroU64, CronOpenError> {
    match value {
        Some(limit) => NonZeroU64::new(limit).ok_or_else(|| {
            CronOpenError::new("max_schedule_rows must be at least 1; 0 is not unlimited")
        }),
        None => Err(CronOpenError::new(
            "max_schedule_rows null is not unlimited; omit the field to use the default of 10",
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddRequest {
    name: String,
    cron: String,
    job: Job,
    input: Value,
}

#[derive(Clone, Copy)]
enum CronVerb {
    Add,
    List,
    Remove,
    Enable,
    Disable,
    Trigger,
}

async fn invoke(cron: &Cron<SharedDb>, verb: CronVerb, body: Value) -> Result<Value, OpError> {
    match verb {
        CronVerb::Add => {
            let request: AddRequest = serde_json::from_value(body).map_err(|error| {
                invalid_input(
                    "CRON.INVALID_SCHEDULE",
                    error.to_string(),
                    "send name, cron, job, and input as JSON",
                )
            })?;
            let id = cron
                .add(NewSchedule {
                    name: request.name,
                    cron: request.cron,
                    job: request.job,
                    input: request.input,
                })
                .await
                .map_err(map_error)?;
            Ok(serde_json::json!({"id": id.get()}))
        }
        CronVerb::List => {
            serde_json::to_value(cron.list().await.map_err(map_error)?).map_err(internal_error)
        }
        CronVerb::Remove => {
            let id = schedule_id(&body)?;
            cron.remove(&id).await.map_err(map_error)?;
            Ok(Value::Null)
        }
        CronVerb::Enable | CronVerb::Disable => {
            let id = schedule_id(&body)?;
            cron.set_enabled(&id, matches!(verb, CronVerb::Enable))
                .await
                .map_err(map_error)?;
            Ok(Value::Null)
        }
        CronVerb::Trigger => {
            let id = schedule_id(&body)?;
            serde_json::to_value(cron.trigger(&id).await.map_err(map_error)?)
                .map_err(internal_error)
        }
    }
}

fn schedule_id(value: &Value) -> Result<ScheduleId, OpError> {
    value
        .get("id")
        .and_then(Value::as_i64)
        .map(ScheduleId::from)
        .ok_or_else(|| {
            invalid_input(
                "CRON.INVALID_ID",
                "the schedule id must be an integer",
                "pass the integer id of an existing schedule",
            )
        })
}

fn invalid_input(code: &'static str, cause: impl Into<String>, recovery: &str) -> OpError {
    OpError::from_code(ErrorKind::InvalidInput, code, cause).with_suggestion(recovery)
}

fn malformed_json(rejection: &JsonRejection) -> OpError {
    invalid_input(
        "CRON.MALFORMED_JSON",
        rejection.to_string(),
        "send a JSON object",
    )
}

fn internal_error(error: serde_json::Error) -> OpError {
    OpError::from_code(
        ErrorKind::Internal,
        "CRON.RESPONSE_ENCODING",
        error.to_string(),
    )
    .with_suggestion("retry the request; the response could not be encoded")
}

fn map_error(error: CronError) -> OpError {
    match error {
        CronError::InvalidCron(_) => invalid_input(
            "CRON.INVALID_CRON",
            "the cron expression is invalid",
            "use a cron expression the scheduler accepts",
        ),
        CronError::Invoke(error) => {
            let (kind, code, recovery) = match &error.kind {
                InvokeErrorKind::InvalidSpec | InvokeErrorKind::UnknownKind => (
                    ErrorKind::InvalidInput,
                    "CRON.INVALID_JOB",
                    "correct the job kind and spec",
                ),
                _ => (
                    ErrorKind::Internal,
                    "CRON.JOB_FAILED",
                    "read the job error and retry the schedule",
                ),
            };
            OpError::from_code(kind, code, error.to_string()).with_suggestion(recovery)
        }
        CronError::NotFound(_) => OpError::from_code(
            ErrorKind::NotFound,
            "CRON.NOT_FOUND",
            "the schedule does not exist",
        )
        .with_suggestion("list schedules and use an existing id"),
        CronError::Storage(error) => {
            OpError::from_code(ErrorKind::Internal, "CRON.STORAGE", error.to_string())
                .with_suggestion("inspect the schedule database and retry")
        }
        CronError::LimitReached { limit } => OpError::from_code(
            ErrorKind::Conflict,
            "CRON.LIMIT_REACHED",
            format!("the schedule limit of {limit} has been reached"),
        )
        .with_suggestion("remove a schedule or raise max_schedule_rows"),
    }
}

/// Registers the six schedule operations on the generated daemon's HTTP router.
pub(crate) fn router(cron: Cron<SharedDb>) -> OpenApiRouter {
    OpenApiRouter::new()
        .routes(routes!(add_route))
        .routes(routes!(list_route))
        .routes(routes!(remove_route))
        .routes(routes!(enable_route))
        .routes(routes!(disable_route))
        .routes(routes!(trigger_route))
        .with_state(cron)
}

async fn http_dispatch(
    cron: Cron<SharedDb>,
    verb: CronVerb,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    match body {
        Ok(Json(body)) => Envelope::from(invoke(&cron, verb, body).await),
        Err(rejection) => Envelope::failure(malformed_json(&rejection)),
    }
}

#[utoipa::path(post, path = api_types::CRON_ADD_PATH, request_body = Value, responses((status = 200)))]
async fn add_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::Add, body).await
}

#[utoipa::path(post, path = api_types::CRON_LIST_PATH, request_body = Value, responses((status = 200)))]
async fn list_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::List, body).await
}

#[utoipa::path(post, path = api_types::CRON_REMOVE_PATH, request_body = Value, responses((status = 200)))]
async fn remove_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::Remove, body).await
}

#[utoipa::path(post, path = api_types::CRON_ENABLE_PATH, request_body = Value, responses((status = 200)))]
async fn enable_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::Enable, body).await
}

#[utoipa::path(post, path = api_types::CRON_DISABLE_PATH, request_body = Value, responses((status = 200)))]
async fn disable_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::Disable, body).await
}

#[utoipa::path(post, path = api_types::CRON_TRIGGER_PATH, request_body = Value, responses((status = 200)))]
async fn trigger_route(
    State(cron): State<Cron<SharedDb>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Envelope<Value> {
    http_dispatch(cron, CronVerb::Trigger, body).await
}

#[cfg(test)]
mod tests {
    use super::{http_dispatch, invoke, open};
    use crate::api_types;
    use axum::Json;
    use sc_command::observability::{CanonicalLog, SharedCanonicalLog};
    use sc_cron::CronApp;
    use sc_observability_types::{LogEvent, ServiceName, v2};
    use sc_runtime_db_sqlite::{SharedDb, SqliteObservability, SqliteObservabilityEvent};
    use sc_storage::StorageError;
    use serde_json::{Value, json};
    use std::sync::{Arc, Mutex};

    struct FailingInvoker(sc_invoke::ErrorKind);

    #[async_trait::async_trait]
    impl sc_invoke::Invoker for FailingInvoker {
        fn kind(&self) -> sc_invoke::JobKind {
            sc_invoke::JobKind::new("controlled").expect("fixed kind")
        }
        fn validate(&self, _: &Value) -> Result<(), sc_invoke::InvokeError> {
            if self.0 == sc_invoke::ErrorKind::InvalidSpec {
                Err(sc_invoke::InvokeError {
                    kind: self.0.clone(),
                    message: "original failure detail".into(),
                })
            } else {
                Ok(())
            }
        }
        async fn invoke(
            &self,
            _: &sc_invoke::Job,
            _: &Value,
            _: &sc_invoke::Env,
            _: tokio_util::sync::CancellationToken,
        ) -> Result<sc_invoke::Output, sc_invoke::InvokeError> {
            Err(sc_invoke::InvokeError {
                kind: self.0.clone(),
                message: "original failure detail".into(),
            })
        }
    }

    async fn post_json(address: std::net::SocketAddr, path: &str, body: Value) -> (u16, Value) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(address)
            .await
            .expect("HTTP connect");
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.0\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(request.as_bytes())
            .await
            .expect("HTTP request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .expect("HTTP response");
        let (headers, body) = response.split_once("\r\n\r\n").expect("HTTP headers");
        let status = headers
            .split_whitespace()
            .nth(1)
            .expect("HTTP status")
            .parse()
            .expect("numeric HTTP status");
        (status, serde_json::from_str(body).expect("JSON envelope"))
    }

    #[tokio::test]
    async fn http_errors_distinguish_invalid_jobs_from_failed_runs() {
        let check = async {
            use sc_invoke::{ErrorKind as Kind, Invokers};
            let mut failures = Vec::new();
            for kind in [
                Kind::InvalidSpec,
                Kind::UnknownKind,
                Kind::Exited { code: Some(7) },
                Kind::Exited { code: None },
                Kind::TimedOut,
                Kind::Cancelled,
                Kind::Panicked,
                Kind::SpawnFailed,
                Kind::BadOutput { item: 3 },
            ] {
                let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
                    .expect("database");
                database
                    .apply_schema(super::SCHEDULES_SCHEMA)
                    .expect("schedule schema");
                let mut invokers = Invokers::new();
                invokers
                    .register(Box::new(FailingInvoker(kind.clone())))
                    .expect("controlled invoker");
                let cron = sc_cron::Cron::new(
                    database,
                    Arc::new(invokers),
                    Arc::new(super::App {
                        allowed_environment: Vec::new(),
                    }),
                );
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                    .await
                    .expect("HTTP listener");
                let address = listener.local_addr().expect("bound address");
                let (router, _) = super::router(cron).split_for_parts();
                let server = tokio::spawn(async move {
                    axum::serve(listener, router).await.expect("HTTP server");
                });
                let validation = matches!(kind, Kind::InvalidSpec | Kind::UnknownKind);
                let job_kind = if kind == Kind::UnknownKind {
                    "missing"
                } else {
                    "controlled"
                };
                let body = json!({
                    "name": "controlled",
                    "cron": "0 * * * * *",
                    "job": {
                        "kind": job_kind,
                        "spec": null,
                        "timeout": {"secs": 1800, "nanos": 0}
                    },
                    "input": null
                });
                let (add_status, added) = post_json(address, api_types::CRON_ADD_PATH, body).await;
                let (status, envelope) = if validation {
                    (add_status, added)
                } else {
                    assert_eq!(add_status, 200);
                    assert_eq!(added["ok"], true, "{added}");
                    post_json(
                        address,
                        api_types::CRON_TRIGGER_PATH,
                        json!({"id": added["data"]["id"]}),
                    )
                    .await
                };
                let expected_status = if validation { 400 } else { 500 };
                let expected_kind = if validation {
                    "invalid_input"
                } else {
                    "internal"
                };
                let expected_code = if validation {
                    "CRON.INVALID_JOB"
                } else {
                    "CRON.JOB_FAILED"
                };
                let expected_message = if kind == Kind::UnknownKind {
                    "UnknownKind: Unregistered job kind".into()
                } else {
                    format!("{kind:?}: original failure detail")
                };
                if status != expected_status
                    || envelope["ok"] != false
                    || envelope["error"]["kind"] != expected_kind
                    || envelope["error"]["code"] != expected_code
                    || envelope["error"]["message"] != expected_message
                {
                    failures.push(format!("{kind:?}: expected {expected_kind}/{expected_code}/{expected_message}, got {envelope}"));
                }
                server.abort();
                assert!(server.await.expect_err("server aborted").is_cancelled());
            }
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        };
        tokio::time::timeout(std::time::Duration::from_secs(1800), check)
            .await
            .expect("failure-only guard: HTTP classification test hung");
    }

    const ENV_TEST_CHILD: &str = "SC_CRON_ENV_TEST_CHILD";

    #[derive(Debug)]
    struct EventLog {
        service: ServiceName,
        events: Mutex<Vec<LogEvent>>,
    }

    impl EventLog {
        fn new() -> Self {
            Self {
                service: ServiceName::new("generated-daemon").expect("valid service name"),
                events: Mutex::new(Vec::new()),
            }
        }

        fn events(&self) -> Vec<LogEvent> {
            self.events
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }
    }

    impl CanonicalLog for EventLog {
        fn service_name(&self) -> &ServiceName {
            &self.service
        }

        fn emit(&self, event: LogEvent) -> Result<(), v2::EventError> {
            self.events
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(event);
            Ok(())
        }
    }

    struct NullSqliteLog;

    impl SqliteObservability for NullSqliteLog {
        fn emit(&self, _event: SqliteObservabilityEvent) -> Result<(), StorageError> {
            Ok(())
        }
    }

    async fn run_job(cron: &sc_cron::Cron<SharedDb>, kind: &str, spec: Value) -> Value {
        let added = http_dispatch(
            cron.clone(),
            super::CronVerb::Add,
            Ok(Json(json!({
                "name": kind,
                "cron": "0 * * * * *",
                "job": {"kind": kind, "spec": spec, "timeout": {"secs": 1800, "nanos": 0}},
                "input": {"source": "generated-daemon"}
            }))),
        )
        .await;
        assert!(added.is_ok(), "generated cron add: {:?}", added.error());
        let id = added.data().expect("generated cron add has data")["id"]
            .as_i64()
            .expect("cron id is an integer");
        let triggered = http_dispatch(
            cron.clone(),
            super::CronVerb::Trigger,
            Ok(Json(json!({"id": id}))),
        )
        .await;
        assert!(
            triggered.is_ok(),
            "generated cron trigger: {:?}",
            triggered.error()
        );
        triggered
            .data()
            .expect("generated cron trigger has data")
            .clone()
    }

    fn schedule_body(name: &str) -> Value {
        json!({
            "name": name,
            "cron": "0 * * * * *",
            "job": {
                "kind": "process",
                "spec": {"argv": [python_command(), "-c", "pass"]},
                "timeout": {"secs": 1800, "nanos": 0}
            },
            "input": Value::Null
        })
    }

    fn open_with_config(config: Value) -> sc_cron::Cron<SharedDb> {
        let logger: SharedCanonicalLog = Arc::new(EventLog::new());
        let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
            .expect("in-memory application database opens");
        open(
            &config,
            database,
            logger,
            std::path::PathBuf::from("cache.sqlite3"),
        )
        .expect("configured cron opens")
        .cron
    }

    fn default_cron_config() -> Value {
        let config: Value = serde_json::from_str(include_str!("../../../config/default.json"))
            .expect("generated default config is valid JSON");
        config.get("cron").cloned().unwrap_or(Value::Null)
    }

    #[test]
    fn app_env_filters_process_environment_in_isolated_child() {
        if std::env::var_os(ENV_TEST_CHILD).is_some() {
            let config: super::Config = serde_json::from_value(default_cron_config())
                .expect("generated cron defaults are valid");
            let app = super::App {
                allowed_environment: config.environment.allow_process,
            };
            let schedule: sc_cron::Schedule = serde_json::from_value(json!({
                "id": 1,
                "name": "environment-check",
                "cron": "* * * * * *",
                "job": {
                    "kind": "process",
                    "spec": {"argv": ["unused"]},
                    "timeout": {"secs": 1, "nanos": 0}
                },
                "input": null,
                "enabled": true,
                "next_due_at": "1970-01-01T00:00:00Z",
                "last_run_at": null,
                "last_error": null
            }))
            .expect("fixed schedule is valid");
            let env = app
                .env(&schedule)
                .expect("allowlisted environment is valid");
            assert_eq!(
                env,
                std::collections::BTreeMap::from([
                    ("PATH".to_owned(), "/fixture/path".to_owned()),
                    ("HOME".to_owned(), "/fixture/home".to_owned()),
                ])
            );
            return;
        }

        let output = std::process::Command::new(
            std::env::current_exe().expect("test executable path is available"),
        )
        .arg("--exact")
        .arg("cron::tests::app_env_filters_process_environment_in_isolated_child")
        .env_clear()
        .env("PATH", "/fixture/path")
        .env("HOME", "/fixture/home")
        .env("OUTSIDE_CRON_ALLOWLIST", "must-not-leak")
        .env(ENV_TEST_CHILD, "1")
        .output()
        .expect("isolated environment test child starts");
        assert!(
            output.status.success(),
            "isolated environment assertion failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn python_command() -> &'static str {
        if cfg!(windows) { "python" } else { "python3" }
    }

    #[test]
    fn zero_and_null_schedule_caps_are_rejected_during_config_load() {
        for (config, expected) in [
            (
                json!({"max_schedule_rows": 0}),
                "max_schedule_rows must be at least 1",
            ),
            (
                json!({"max_schedule_rows": null}),
                "omit the field to use the default of 10",
            ),
        ] {
            let logger: SharedCanonicalLog = Arc::new(EventLog::new());
            let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
                .expect("in-memory application database opens");
            let Err(error) = open(
                &config,
                database,
                logger,
                std::path::PathBuf::from("cache.sqlite3"),
            ) else {
                panic!("invalid cap was accepted");
            };
            assert!(
                error.to_string().contains(expected),
                "{} does not contain {expected}",
                error
            );
        }
        let omitted: super::Config =
            serde_json::from_value(json!({})).expect("omitted fields use defaults");
        assert_eq!(omitted.max_schedule_rows, Some(10));
    }

    #[tokio::test]
    async fn configured_default_caps_ten_rows() {
        let capped = open_with_config(default_cron_config());
        for index in 0..10 {
            invoke(
                &capped,
                super::CronVerb::Add,
                schedule_body(&format!("schedule-{index}")),
            )
            .await
            .expect("schedule is below the default limit");
        }
        let error = invoke(&capped, super::CronVerb::Add, schedule_body("schedule-10"))
            .await
            .expect_err("the default limit rejects the eleventh row");
        assert_eq!(error.code.as_str(), "CRON.LIMIT_REACHED");
        let wire = serde_json::to_value(&error).expect("error wire");
        assert!(wire["suggested_action"].is_string());
    }

    #[tokio::test]
    async fn bad_schedule_keeps_the_serde_cause() {
        let cron = open_with_config(json!({}));
        let error = invoke(&cron, super::CronVerb::Add, json!({"name": "partial"}))
            .await
            .expect_err("incomplete schedule");
        assert_eq!(error.code.as_str(), "CRON.INVALID_SCHEDULE");
        assert!(error.message.contains("missing field"), "{}", error.message);
        let wire = serde_json::to_value(&error).expect("error wire");
        assert!(wire["suggested_action"].is_string());
        let missing_id = invoke(&cron, super::CronVerb::Remove, json!({}))
            .await
            .expect_err("missing id");
        assert_eq!(missing_id.code.as_str(), "CRON.INVALID_ID");
        assert!(serde_json::to_value(&missing_id).expect("wire")["suggested_action"].is_string());
    }

    #[tokio::test]
    async fn trigger_uses_the_scheduler_cancellation_parent() {
        let logger: SharedCanonicalLog = Arc::new(EventLog::new());
        let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
            .expect("in-memory application database opens");
        let opened = open(
            &json!({"max_schedule_rows": 10}),
            database,
            logger,
            std::path::PathBuf::from("cache.sqlite3"),
        )
        .expect("cron opens");
        let added = invoke(
            &opened.cron,
            super::CronVerb::Add,
            json!({
                "name": "sleep",
                "cron": "0 * * * * *",
                "job": {
                    "kind": "process",
                    "spec": {"argv": [python_command(), "-c", "import time; time.sleep(30)"]},
                    "timeout": {"secs": 30, "nanos": 0}
                },
                "input": null
            }),
        )
        .await
        .expect("schedule is stored before cancellation");
        opened.cancel.cancel();
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            invoke(
                &opened.cron,
                super::CronVerb::Trigger,
                json!({"id": added["id"]}),
            ),
        )
        .await
        .expect("trigger follows the scheduler cancellation parent")
        .expect_err("cancelled trigger");
        assert_eq!(error.code.as_str(), "CRON.JOB_FAILED");
        assert!(error.message.contains("Cancelled"), "{}", error.message);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn default_generated_cron_runs_process_and_monty_and_logs_without_storing_output() {
        let logger = Arc::new(EventLog::new());
        let shared_logger: SharedCanonicalLog = logger.clone();
        let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
            .expect("in-memory application database opens");
        let cron = open(
            &default_cron_config(),
            database,
            shared_logger,
            std::path::PathBuf::from("cache.sqlite3"),
        )
        .expect("default cron opens")
        .cron;
        let process = run_job(
            &cron,
            "process",
            json!({
                "argv": [
                    python_command(),
                    "-c",
                    "import json; print(json.dumps({'line':'process-one'})); print(json.dumps({'line':'process-two'}))"
                ]
            }),
        )
        .await;
        let second = run_job(
            &cron,
            "process",
            json!({
                "argv": [
                    python_command(),
                    "-c",
                    "import json; print(json.dumps({'line':'process-three'}))"
                ]
            }),
        )
        .await;

        let events = logger.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].target.as_str(), "cron.run");
        assert_eq!(events[0].action.as_str(), "invoke");
        assert_eq!(events[0].fields["output"], process);
        assert_eq!(events[1].target.as_str(), "cron.run");
        assert_eq!(events[1].action.as_str(), "invoke");
        assert_eq!(events[1].fields["output"], second);
        assert_eq!(second, json!([{"line": "process-three"}]));

        let schedules = http_dispatch(cron, super::CronVerb::List, Ok(Json(Value::Null))).await;
        assert!(
            schedules.is_ok(),
            "generated cron list: {:?}",
            schedules.error()
        );
        let schedules = schedules.data().expect("generated cron list has data");
        let rows = schedules.as_array().expect("cron list is an array");
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| row["input"] == json!({"source": "generated-daemon"}))
        );
        assert!(rows.iter().all(|row| row.get("output").is_none()));
    }

    #[test]
    fn a_cron_tick_runs_builtin_and_the_python_spawn() {
        if std::env::var_os("BD_CACHE_CRON_TICK_CHILD").is_some() {
            #[cfg(unix)]
            python_protocol();
            return;
        }
        builtin_tick_records_a_lease_or_outcome();
        #[cfg(unix)]
        {
            let output = std::process::Command::new(
                std::env::current_exe().expect("test executable path is available"),
            )
            .arg("--exact")
            .arg("cron::tests::a_cron_tick_runs_builtin_and_the_python_spawn")
            .env("BD_CACHE_CRON_TICK_CHILD", "1")
            .env("CAPTURE", "cron-tick-capture")
            .env("OUTSIDE", "leak")
            .output()
            .expect("python protocol child");
            assert!(
                output.status.success(),
                "python protocol: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    fn builtin_tick_records_a_lease_or_outcome() {
        let root = tempfile::tempdir().expect("temp dir");
        let path = root.path().join("cache.sqlite3");
        let store = bd_cache_store::SqliteStore::open_fresh(&path).expect("cache file");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let logger: SharedCanonicalLog = Arc::new(EventLog::new());
            let cron = open(
                &default_cron_config(),
                store.database(),
                logger,
                path.clone(),
            )
            .expect("cron")
            .cron;
            let builtin = cron
                .add(sc_cron::NewSchedule {
                    name: "bd-cache.sync.builtin".into(),
                    cron: "0 * * * * *".into(),
                    job: sc_invoke::Job {
                        kind: sc_invoke::JobKind::new("cache-builtin").unwrap(),
                        spec: json!({
                            "target": "builtin",
                            "budget_ms": 25000,
                            "hook_reserve_ms": 5000
                        }),
                        timeout: std::time::Duration::from_secs(30),
                    },
                    input: json!({}),
                })
                .await
                .expect("builtin row");
            let output = cron.trigger(&builtin).await.expect("builtin tick");
            let recorded = serde_json::to_string(&output).expect("builtin outcome");
            let listed = cron.list().await.expect("schedules after the tick");
            let stored = listed
                .iter()
                .find(|row| row.id == builtin)
                .expect("builtin row");
            let lease_rows: i64 = rusqlite::Connection::open(&path)
                .and_then(|connection| {
                    connection.query_row("SELECT COUNT(*) FROM tick_lease", [], |row| row.get(0))
                })
                .unwrap_or(0);
            assert!(
                recorded.contains("\"outcome\"") || stored.last_run_at.is_some() || lease_rows > 0,
                "the tick records a lease or a run outcome: {recorded} lease_rows={lease_rows}"
            );
            assert!(!recorded.contains("python payload"), "{recorded}");
            assert!(!recorded.contains("Unregistered"), "{recorded}");
        });
    }

    #[cfg(unix)]
    fn python_protocol() {
        let root = tempfile::tempdir().expect("temp dir");
        let path = root.path().join("cache.sqlite3");
        let store = bd_cache_store::SqliteStore::open_fresh(&path).expect("cache file");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let capture = root.path().join("python-capture");
        let script = root.path().join("python-stub");
        let capture_text = capture.display().to_string();
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\ninput=$(cat)\nprintf '%s\\n' \"$input\" >> '{capture}'\nif [ -n \"$OUTSIDE\" ]; then printf 'LEAK\\n' >> '{capture}'; fi\nif printf '%s' \"$input\" | grep -q cron.tick; then\npython3 -c 'import os,sqlite3; c=sqlite3.connect(os.environ[\"BD_CACHE_PATH\"]); n=c.execute(\"select count(*) from tick_lease\").fetchone()[0]; open(\"{capture}.lease\",\"w\").write(str(n))'\nfi\nprintf '%s\\n' '{{\"action\":\"continue\"}}'\n",
                capture = capture_text,
            ),
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let logger: SharedCanonicalLog = Arc::new(EventLog::new());
            let cron = open(
                &default_cron_config(),
                store.database(),
                logger,
                path.clone(),
            )
            .expect("cron")
            .cron;
            let python = cron
                .add(sc_cron::NewSchedule {
                    name: "bd-cache.sync.python".into(),
                    cron: "0 * * * * *".into(),
                    job: sc_invoke::Job {
                        kind: sc_invoke::JobKind::new("cache-python").unwrap(),
                        spec: json!({
                            "target": "python",
                            "interpreter": script,
                            "module": "pkg.sync",
                            "cache_path": path,
                            "env": ["CAPTURE"],
                            "timeout_ms": 60_000
                        }),
                        timeout: std::time::Duration::from_secs(30),
                    },
                    input: json!({}),
                })
                .await
                .expect("python row");
            cron.trigger(&python).await.expect("python tick");
            let seen = std::fs::read_to_string(&capture).expect("python capture");
            assert!(seen.contains("sc-cron.hook.v1"), "{seen}");
            assert!(seen.contains("cron.stop"), "{seen}");
            assert!(seen.contains("cron.tick"), "{seen}");
            assert!(!seen.contains("LEAK"), "{seen}");
            let leased = std::fs::read_to_string(format!("{capture_text}.lease")).expect("lease");
            assert_eq!(leased.trim(), "1");
        });
    }
}
