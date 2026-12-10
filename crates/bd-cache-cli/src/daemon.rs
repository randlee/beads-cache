//! Unix-socket client. `bdc` starts the daemon on first use and posts the
//! original request JSON. The daemon calls `bd_cache_api::decode`.
//!
//! A start that never accepts the socket is `DAEMON.NOT_RUNNING` (kind
//! `unavailable`, retryable, exit 3). That outcome is not an [`ApiError`].
//!
//! On Windows the socket is not available, so `post` returns that error and
//! the Unix client below is not called.
#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        unused_variables,
        unused_mut,
        unreachable_code,
        clippy::unused_async,
        reason = "Windows has no Unix socket; post returns DAEMON.NOT_RUNNING and these helpers stay for the Unix client"
    )
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bd_cache_api::{
    ApiError, Command as ApiCommand, SocketParts, canonical_json, classify_code, daemon_socket_path,
};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_observability_types::ErrorCode;
use sc_transport::CODE_DAEMON_NOT_RUNNING;
use serde_json::{Value, json};

use crate::commands::signal::{Signals, StopFlag};
use crate::config::Settings;

const LISTEN_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
const DEFAULT_CONFIG: &str = include_str!("daemon_default.json");

/// Why the CLI did not get a finished reply from a running daemon.
///
/// Connect failures stay `DAEMON.NOT_RUNNING`. A failure after the request was
/// sent is not retried: the work may already be running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartCause {
    /// `bd-cache-daemon` was not next to this binary.
    MissingBinary,
    /// The daemon home or a pid file could not be written.
    UnwritableHome,
    /// `spawn` failed.
    SpawnFailed,
    /// The process exited before the socket accepted a connection.
    ExitedEarly,
    /// The socket was not accepting when the start deadline passed.
    StartTimeout,
    /// The request was sent and the reply did not arrive.
    RequestFailedAfterSend,
    /// The socket could not be connected, or this OS has no Unix socket.
    Connect,
}

impl StartCause {
    /// The `details.cause` token.
    #[must_use]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::MissingBinary => "missing_binary",
            Self::UnwritableHome => "unwritable_home",
            Self::SpawnFailed => "spawn_failed",
            Self::ExitedEarly => "exited_early",
            Self::StartTimeout => "start_timeout",
            Self::RequestFailedAfterSend => "request_failed_after_send",
            Self::Connect => "connect",
        }
    }

    fn suggestion(self) -> &'static str {
        match self {
            Self::RequestFailedAfterSend => {
                "the request may already have run; check the cache before retrying"
            }
            Self::MissingBinary => "build bd-cache-daemon and leave it beside bdc",
            Self::UnwritableHome => "make the daemon home and the pid file writable",
            Self::SpawnFailed | Self::ExitedEarly | Self::StartTimeout | Self::Connect => {
                "retry the command once the daemon can accept its Unix socket"
            }
        }
    }
}

/// The CLI never reached a daemon on the Unix socket.
#[derive(Debug)]
pub(crate) struct NotRunning {
    /// What the CLI saw.
    pub(crate) message: String,
    /// A connect failure may be retried. A failure after the request was sent may not.
    pub(crate) retryable: bool,
    /// What the caller can do.
    pub(crate) suggestion: String,
    /// Which start step failed.
    pub(crate) cause: StartCause,
}

/// sc-runtime's private handler cap. A one-shot that outlives it is still running.
const RUNTIME_REQUEST_TIMEOUT: &str = "RUNTIME.REQUEST_TIMEOUT";

/// Posts `request` and returns the envelope's `data`.
///
/// # Errors
///
/// [`NotRunning`] when the socket never accepts. [`ApiError`] when the daemon
/// answers with a failed envelope or exits during startup with a cache code.
pub(crate) fn post(
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
) -> Result<Value, PostError> {
    #[cfg(not(unix))]
    {
        let _ = (command, request, settings);
        Err(transport_unavailable())
    }
    #[cfg(unix)]
    {
        let rt = crate::commands::runtime::runtime().map_err(PostError::Api)?;
        let result = rt.block_on(post_async(command, request, settings, None));
        rt.shutdown_timeout(crate::commands::runtime::ONE_SHOT_TEARDOWN);
        result
    }
}

/// `cache cron run` without `--once`: stay on the socket until a signal.
///
/// The CLI writes the stopped reply itself. The daemon's request ends when
/// this client drops the connection.
pub(crate) fn cron_until_signal(
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
    signals: &Signals,
    shutdown_timeout: Duration,
) -> Result<Value, PostError> {
    #[cfg(not(unix))]
    {
        let _ = (command, request, settings, signals, shutdown_timeout);
        Err(transport_unavailable())
    }
    #[cfg(unix)]
    {
        let rt = crate::commands::runtime::runtime().map_err(PostError::Api)?;
        let stop = signals.stop().clone();
        let hurry = signals.hurry().clone();
        let result = rt.block_on(async {
            let socket = ensure_daemon(settings).await?;
            eprintln!("worker started");
            // The scheduler runs on the daemon worker. This post only starts
            // it and returns. It is not held open for the life of the run, so
            // the 600s one-shot timeout does not apply. The process then waits
            // for the stop signal locally.
            let posted = post_on(&socket, command, request, settings, Some(LISTEN_TIMEOUT)).await?;
            if posted.get("started").and_then(Value::as_bool) != Some(true) {
                return Ok(posted);
            }
            until_stopped(stop).await;
            tokio::select! {
                () = tokio::time::sleep(shutdown_timeout) => {}
                () = until_stopped(hurry) => {}
            }
            crate::commands::signal::signal_daemon();
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok(json!({
                "once": false,
                "stopped": true,
                "drained": true,
                "idle": true,
            }))
        });
        rt.shutdown_timeout(crate::commands::runtime::ONE_SHOT_TEARDOWN);
        result
    }
}

/// A post failure: a typed cache error, a daemon envelope, or the socket never came up.
#[derive(Debug)]
pub(crate) enum PostError {
    /// The CLI decided this before the daemon answered.
    Api(ApiError),
    /// The daemon's envelope, printed unchanged.
    Reported {
        /// Process exit.
        exit: i32,
        /// One JSON envelope and a newline.
        body: String,
    },
    /// The CLI never reached the daemon.
    NotRunning(NotRunning),
}

async fn post_async(
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
    stop: Option<StopFlag>,
) -> Result<Value, PostError> {
    let socket = ensure_daemon(settings).await?;
    if let Some(stop) = stop
        && stop.is_stopped()
    {
        return Ok(json!({
            "once": false,
            "stopped": true,
            "drained": true,
            "idle": true,
        }));
    }
    post_on(&socket, command, request, settings, Some(REQUEST_TIMEOUT)).await
}

async fn post_on(
    socket: &Path,
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
    timeout: Option<Duration>,
) -> Result<Value, PostError> {
    #[cfg(not(unix))]
    {
        let _ = (socket, command, request, settings, timeout);
        Err(transport_unavailable())
    }
    #[cfg(unix)]
    {
        let mut builder = reqwest::Client::builder().unix_socket(socket);
        if let Some(timeout) = timeout {
            builder = builder.timeout(timeout);
        }
        let client = builder.build().map_err(|error| {
            start_failed(
                StartCause::Connect,
                format!("the Unix socket client could not be built: {error}"),
            )
        })?;
        let body = json!({
            "command": command.path(),
            "request": request,
            "settings": settings.overlay().to_value(),
            "client_pid": std::process::id(),
        });
        let response = client
            .post("http://localhost/ops/bdc")
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                let message = format!("the daemon did not accept the Unix socket: {error}");
                if error.is_timeout() || (!error.is_connect() && error.is_request()) {
                    not_running_sent(message)
                } else {
                    start_failed(StartCause::Connect, message)
                }
            })?;
        let text = response.text().await.map_err(|error| {
            start_failed(
                StartCause::RequestFailedAfterSend,
                format!("the daemon's reply could not be read: {error}"),
            )
        })?;
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            start_failed(
                StartCause::RequestFailedAfterSend,
                format!("the daemon's reply was not an envelope: {error}"),
            )
        })?;
        if value.get("ok").and_then(Value::as_bool) == Some(true) {
            return Ok(value.get("data").cloned().unwrap_or(Value::Null));
        }
        Err(reported_reply(command, &text, &value))
    }
}

async fn ensure_daemon(settings: &Settings) -> Result<PathBuf, PostError> {
    let socket = socket_path(settings);
    retire_previous(settings, &socket);
    if unix_connect(&socket) {
        note_pid_file(&socket);
        return Ok(socket);
    }
    let _ = fs::remove_file(&socket);
    let binary = daemon_binary().ok_or_else(|| {
        start_failed(
            StartCause::MissingBinary,
            "the bd-cache-daemon binary was not found beside bdc",
        )
    })?;
    if !binary.is_file() {
        return Err(start_failed(
            StartCause::MissingBinary,
            format!(
                "the bd-cache-daemon binary was not found at {}",
                binary.display()
            ),
        ));
    }
    let home = daemon_home(&settings.repo, &socket);
    fs::create_dir_all(home.join("config")).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!("the daemon home could not be created: {error}"),
        )
    })?;
    fs::write(home.join("config").join("default.json"), DEFAULT_CONFIG).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!("the daemon config could not be written: {error}"),
        )
    })?;
    let mut child = Command::new(&binary);
    child
        .arg("--endpoint")
        .arg(format!("uds:{}", socket.display()))
        .current_dir(&home)
        .env_clear()
        .envs(forwarded_env(settings))
        .envs(bd_on_path(&home, settings)?)
        .env("XDG_RUNTIME_DIR", &home)
        .env("BD_CACHE_SOCKET", &socket);
    // A client's HOME is what hook and Python children keep. The daemon's
    // own directory is only the fallback when the client has none.
    if std::env::var_os("HOME").is_none() {
        child.env("HOME", &home);
    }
    child
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // posix_spawn keeps every descriptor the client still has open. One of
    // those is the pipe `bdc`'s parent is reading, so that parent never sees
    // EOF. Drop them after stdio is in place.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `pre_exec` runs in the forked child, before `exec`.
        // `close` is async-signal-safe; a descriptor that is not open returns
        // EBADF and is ignored.
        unsafe {
            child.pre_exec(|| {
                for fd in 3..1024 {
                    rustix::io::close(fd);
                }
                Ok(())
            });
        }
    }
    let mut child = child.spawn().map_err(|error| {
        start_failed(
            StartCause::SpawnFailed,
            format!(
                "the daemon could not be started from {}: {error}",
                binary.display()
            ),
        )
    })?;
    let pid = child.id();
    crate::commands::signal::remember_daemon(pid);
    let pid = pid.to_string();
    if let Err(error) = write_pid(&pid_path(&socket), &pid)
        .and_then(|()| write_pid(&settings.repo.join(".beads").join("bd-cache.pid"), &pid))
    {
        let _ = child.kill();
        return Err(error);
    }
    wait_for_socket(socket, child).await
}

async fn wait_for_socket(
    socket: PathBuf,
    mut child: std::process::Child,
) -> Result<PathBuf, PostError> {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let started = Instant::now();
    let mut stderr_text = String::new();
    loop {
        if unix_connect(&socket) {
            // The child stays up for the next command. Its pipes are dropped
            // here; the process itself is not waited.
            drop(stdout);
            drop(stderr);
            return Ok(socket);
        }
        if let Some(status) = child.try_wait().map_err(|error| {
            start_failed(
                StartCause::ExitedEarly,
                format!("the daemon process could not be polled: {error}"),
            )
        })? {
            if let Some(mut err) = stderr {
                let _ = std::io::Read::read_to_string(&mut err, &mut stderr_text);
            }
            if let Some(reported) = startup_reported(&stderr_text) {
                return Err(reported);
            }
            return Err(start_failed(
                StartCause::ExitedEarly,
                format!(
                    "the daemon exited {status} before accepting the Unix socket: {stderr_text}"
                ),
            ));
        }
        if started.elapsed() > LISTEN_TIMEOUT {
            let _ = child.kill();
            return Err(start_failed(
                StartCause::StartTimeout,
                "the daemon did not accept the Unix socket before the start deadline",
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn startup_reported(stderr: &str) -> Option<PostError> {
    let line = stderr.lines().find(|line| !line.is_empty())?;
    if let Some(error) = line.strip_prefix("ENVELOPE ") {
        let value: Value = serde_json::from_str(error).ok()?;
        let code = value
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("");
        let (_, exit) = classify_code(code);
        let body = if error.ends_with('\n') {
            error.to_owned()
        } else {
            format!("{error}\n")
        };
        return Some(PostError::Reported { exit, body });
    }
    let code = line.split_whitespace().next()?;
    if !code.contains('.') {
        return None;
    }
    let message = line[code.len()..].trim();
    let (kind, exit) = classify_code(code);
    let error = OpError::new(command_kind(kind), ErrorCode::new_owned(code), message)
        .with_suggestion("inspect the daemon's stderr");
    let envelope = Envelope::<Value>::failure(error);
    let body = match serde_json::to_string(&envelope) {
        Ok(text) => format!("{text}\n"),
        Err(_) => format!(
            "{}\n",
            json!({
                "version": "1",
                "ok": false,
                "data": null,
                "error": {
                    "kind": kind_name(kind),
                    "code": code,
                    "message": message,
                    "details": {},
                    "suggested_action": "inspect the daemon's stderr",
                }
            })
        ),
    };
    Some(PostError::Reported { exit, body })
}

fn reported_reply(command: ApiCommand, text: &str, value: &Value) -> PostError {
    let code = value
        .get("error")
        .and_then(|error| error.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let (_, exit) = classify_code(code);
    if code == RUNTIME_REQUEST_TIMEOUT && outlives_handler_cap(command) {
        return PostError::Reported {
            exit,
            body: unknown_outcome_envelope(),
        };
    }
    let body = if text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    };
    PostError::Reported { exit, body }
}

fn outlives_handler_cap(command: ApiCommand) -> bool {
    matches!(command, ApiCommand::CronRun | ApiCommand::CacheTick)
}

/// The handler cap answered before the one-shot finished. The work continues.
fn unknown_outcome_envelope() -> String {
    format!(
        "{}\n",
        json!({
            "version": "1",
            "ok": false,
            "data": null,
            "error": {
                "kind": "unavailable",
                "code": RUNTIME_REQUEST_TIMEOUT,
                "message": "the outcome is unknown and the work may still be running",
                "details": {"outcome": "unknown", "still_running": true},
                "suggested_action": "check the cache before retrying; the one-shot was not cancelled"
            }
        })
    )
}

fn kind_name(kind: bd_cache_api::ErrorKind) -> &'static str {
    match kind {
        bd_cache_api::ErrorKind::InvalidInput => "invalid_input",
        bd_cache_api::ErrorKind::NotFound => "not_found",
        bd_cache_api::ErrorKind::Unavailable => "unavailable",
        bd_cache_api::ErrorKind::Conflict => "conflict",
        bd_cache_api::ErrorKind::Internal => "internal",
    }
}

/// Puts `--bd` on `PATH` as `bd`, so the daemon's sync jobs spawn the same binary.
///
/// An absolute `--bd` that cannot be linked is `DAEMON.NOT_RUNNING`. The daemon
/// does not fall back to a different `bd` on `PATH`.
fn bd_on_path(home: &Path, settings: &Settings) -> Result<BTreeMap<String, String>, PostError> {
    let mut env = BTreeMap::new();
    let bd = Path::new(&settings.bd);
    if !bd.is_absolute() {
        return Ok(env);
    }
    let bin = home.join("bin");
    fs::create_dir_all(&bin).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!(
                "the directory for --bd could not be created at {}: {error}",
                bin.display()
            ),
        )
    })?;
    let link = bin.join("bd");
    let _ = fs::remove_file(&link);
    #[cfg(unix)]
    std::os::unix::fs::symlink(bd, &link).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!(
                "--bd {} could not be linked at {}: {error}",
                bd.display(),
                link.display()
            ),
        )
    })?;
    #[cfg(not(unix))]
    {
        let _ = &link;
        Err(start_failed(
            StartCause::SpawnFailed,
            format!(
                "--bd {} cannot be linked on this operating system",
                bd.display()
            ),
        ))
    }
    #[cfg(unix)]
    {
        let rest = match std::env::var_os("PATH") {
            Some(path) => path.to_string_lossy().into_owned(),
            None => "/usr/bin:/bin".to_owned(),
        };
        env.insert("PATH".to_owned(), format!("{}:{rest}", bin.display()));
        Ok(env)
    }
}

fn forwarded_env(settings: &Settings) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for (key, value) in std::env::vars() {
        if key.starts_with("BD_CACHE__") || key == "BD_CACHE_SETTINGS" || key == "BD_CACHE_REPO" {
            continue;
        }
        env.insert(key, value);
    }
    if let Some(dir) = &settings.beads_dir_env {
        env.insert("BEADS_DIR".to_owned(), dir.to_string_lossy().into_owned());
    }
    env.insert("BD_CACHE_REPO".to_owned(), path_text(&settings.repo));
    env.insert("BD_CACHE_BD".to_owned(), settings.bd.clone());
    let overlay_value = settings.overlay().to_value();
    let overlay =
        serde_json::to_string(&overlay_value).unwrap_or_else(|_| overlay_value.to_string());
    env.insert("BD_CACHE_SETTINGS".to_owned(), overlay);
    env
}

fn daemon_home(repo: &Path, socket: &Path) -> PathBuf {
    let name = socket.file_name().unwrap_or(std::ffi::OsStr::new("daemon"));
    repo.join(".beads").join("bd-cache-daemon").join(name)
}

fn socket_path(settings: &Settings) -> PathBuf {
    let overlay = canonical_json(&settings.overlay().to_value());
    let beads = match &settings.beads_dir_env {
        Some(dir) => PathBuf::from(dir),
        None => settings.repo.join(".beads"),
    };
    let toml = fs::read(beads.join("bd-cache.toml")).unwrap_or_default();
    let env: Vec<(String, String)> = std::env::vars().collect();
    daemon_socket_path(&SocketParts {
        repo: &settings.repo,
        bd: &settings.bd,
        beads_dir: settings.beads_dir_env.as_deref().map(Path::new),
        overlay_json: &overlay,
        toml_bytes: &toml,
        env: &env,
    })
}

fn generation(settings: &Settings) -> u64 {
    socket_path(settings)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.strip_prefix("bdc-"))
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

/// A new generation gets its own socket. The previous daemon for this
/// repository holds the instance lock, so it is stopped first.
fn retire_previous(settings: &Settings, socket: &Path) {
    let beads = settings.repo.join(".beads");
    let key_path = beads.join("bd-cache.key");
    let current = generation(settings).to_string();
    let previous = fs::read_to_string(&key_path).unwrap_or_default();
    if previous == current {
        return;
    }
    if let Ok(pid) = fs::read_to_string(beads.join("bd-cache.pid"))
        && let Ok(pid) = pid.trim().parse::<u32>()
    {
        // `kill` is not on a PATH of `:/usr/bin`. Signal the pid directly.
        crate::commands::signal::terminate_pid(pid);
        // sc-runtime drains for 30s and then waits a 1s backstop. A replacement
        // that starts sooner loses the instance lock to the daemon still exiting.
        let started = Instant::now();
        let bound = Duration::from_secs(31);
        while started.elapsed() < bound {
            if !crate::commands::signal::pid_alive(pid) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if crate::commands::signal::pid_alive(pid) {
            crate::commands::signal::kill_pid(pid);
            let escalated = Instant::now();
            while escalated.elapsed() < Duration::from_secs(2) {
                if !crate::commands::signal::pid_alive(pid) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    let _ = fs::remove_file(socket);
    let _ = fs::write(key_path, current);
}

fn note_pid_file(socket: &Path) {
    if let Ok(text) = fs::read_to_string(pid_path(socket))
        && let Ok(pid) = text.trim().parse::<u32>()
    {
        crate::commands::signal::remember_daemon(pid);
    }
}

fn pid_path(socket: &Path) -> PathBuf {
    let mut path = socket.as_os_str().to_owned();
    path.push(".pid");
    PathBuf::from(path)
}

fn daemon_binary() -> Option<PathBuf> {
    if let Some(from_env) = std::env::var_os("BD_CACHE_DAEMON") {
        return Some(PathBuf::from(from_env));
    }
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    let sibling = parent.join("bd-cache-daemon");
    if sibling.is_file() {
        return Some(sibling);
    }
    if let Some(grand) = parent.parent() {
        let debug = grand.join("bd-cache-daemon");
        if debug.is_file() {
            return Some(debug);
        }
    }
    Some(sibling)
}

fn unix_connect(socket: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(socket).is_ok()
    }
    #[cfg(not(unix))]
    {
        let _ = socket;
        false
    }
}

async fn until_stopped(flag: StopFlag) {
    loop {
        if flag.is_stopped() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn write_pid(path: &Path, pid: &str) -> Result<(), PostError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            start_failed(
                StartCause::UnwritableHome,
                format!(
                    "the pid directory {} could not be created: {error}",
                    parent.display()
                ),
            )
        })?;
    }
    fs::write(path, pid).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!(
                "the pid file {} could not be written: {error}",
                path.display()
            ),
        )
    })
}

fn start_failed(cause: StartCause, message: impl Into<String>) -> PostError {
    PostError::NotRunning(NotRunning {
        message: message.into(),
        retryable: cause != StartCause::RequestFailedAfterSend,
        suggestion: cause.suggestion().to_owned(),
        cause,
    })
}

fn not_running_sent(message: impl Into<String>) -> PostError {
    start_failed(StartCause::RequestFailedAfterSend, message)
}

#[cfg(not(unix))]
fn transport_unavailable() -> PostError {
    PostError::NotRunning(NotRunning {
        message:
            "the daemon speaks a Unix socket; this operating system has no Unix socket transport"
                .to_owned(),
        retryable: false,
        suggestion: "run bdc on a system that provides Unix sockets".to_owned(),
        cause: StartCause::Connect,
    })
}

fn command_kind(kind: bd_cache_api::ErrorKind) -> ErrorKind {
    match kind {
        bd_cache_api::ErrorKind::InvalidInput => ErrorKind::InvalidInput,
        bd_cache_api::ErrorKind::NotFound => ErrorKind::NotFound,
        bd_cache_api::ErrorKind::Unavailable => ErrorKind::Unavailable,
        bd_cache_api::ErrorKind::Conflict => ErrorKind::Conflict,
        bd_cache_api::ErrorKind::Internal => ErrorKind::Internal,
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The envelope of a daemon the CLI never reached.
#[must_use]
pub(crate) fn not_running_envelope(
    message: &str,
    retryable: bool,
    suggestion: &str,
    cause: StartCause,
) -> String {
    let details = json!({"retryable": retryable, "cause": cause.as_str()});
    let error = OpError::new(
        ErrorKind::Unavailable,
        ErrorCode::new_owned(CODE_DAEMON_NOT_RUNNING),
        message,
    )
    .with_details(details.clone())
    .with_suggestion(suggestion);
    let envelope = Envelope::<Value>::failure(error);
    let text = serde_json::to_string(&envelope).unwrap_or_else(|_| {
        json!({
            "version": "1",
            "ok": false,
            "data": null,
            "error": {
                "kind": "unavailable",
                "code": CODE_DAEMON_NOT_RUNNING,
                "message": message,
                "details": details,
                "suggested_action": suggestion,
            }
        })
        .to_string()
    });
    format!("{text}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reported_body(error: PostError) -> String {
        match error {
            PostError::Reported { body, .. } => body,
            PostError::Api(_) | PostError::NotRunning(_) => String::new(),
        }
    }

    #[test]
    fn a_capped_one_shot_says_the_outcome_is_unknown() {
        let text =
            r#"{"ok":false,"error":{"code":"RUNTIME.REQUEST_TIMEOUT","message":"deadline"}}"#;
        let value = serde_json::from_str(text).unwrap_or(Value::Null);
        let body = reported_body(reported_reply(ApiCommand::CacheTick, text, &value));
        assert!(
            body.contains("the outcome is unknown and the work may still be running"),
            "{body}"
        );
        assert!(body.contains("\"still_running\":true"), "{body}");
        let kept = reported_body(reported_reply(ApiCommand::IssuesGet, text, &value));
        assert!(!kept.contains("outcome is unknown"), "{kept}");
    }

    #[test]
    fn startup_exit_comes_from_classify_code() {
        let usage = match startup_reported("CLI.USAGE the arguments were refused") {
            Some(PostError::Reported { exit, .. }) => exit,
            _ => -1,
        };
        assert_eq!(usage, 2);
        let (exit, body) =
            match startup_reported("BD_CACHE.NO_DATABASE the repository has no database") {
                Some(PostError::Reported { exit, body }) => (exit, body),
                _ => (-1, String::new()),
            };
        assert_eq!(exit, 3);
        assert!(body.contains("BD_CACHE.NO_DATABASE"), "{body}");
    }

    #[test]
    fn after_send_is_not_retried() {
        let (cause, retryable) = match not_running_sent("the reply timed out") {
            PostError::NotRunning(down) => (Some(down.cause), down.retryable),
            PostError::Api(_) | PostError::Reported { .. } => (None, true),
        };
        assert_eq!(cause, Some(StartCause::RequestFailedAfterSend));
        assert!(!retryable);
    }
}
