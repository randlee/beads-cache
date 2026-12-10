//! Unix-socket client. `bdc` starts the daemon on first use and posts the
//! original request JSON. The daemon calls `bd_cache_api::decode`.
//!
//! A start that never accepts the socket is `DAEMON.NOT_RUNNING` (kind
//! `unavailable`, retryable, exit 3). That outcome is not an [`ApiError`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bd_cache_api::{ApiError, Command as ApiCommand};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_observability_types::ErrorCode;
use sc_transport::CODE_DAEMON_NOT_RUNNING;
use serde_json::{Map, Value, json};

use crate::commands::signal::{Signals, StopFlag};
use crate::config::Settings;

const LISTEN_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
const DEFAULT_CONFIG: &str = include_str!("daemon_default.json");

/// The CLI never reached a daemon on the Unix socket.
#[derive(Debug)]
pub(crate) struct NotRunning {
    /// What the CLI saw.
    pub(crate) message: String,
}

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
    let rt = crate::commands::runtime::runtime().map_err(PostError::Api)?;
    let result = rt.block_on(post_async(command, request, settings, None));
    rt.shutdown_timeout(crate::commands::runtime::ONE_SHOT_TEARDOWN);
    result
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
    shutdown_timeout_ms: u64,
) -> Result<Value, PostError> {
    let rt = crate::commands::runtime::runtime().map_err(PostError::Api)?;
    let stop = signals.stop().clone();
    let hurry = signals.hurry().clone();
    let result = rt.block_on(async {
        let socket = ensure_daemon(settings).await?;
        eprintln!("worker started");
        // The request stays open so the daemon keeps the worker. Dropping it
        // after the grace period cancels that worker and its process trees.
        let mut posted = Box::pin(post_on(&socket, command, request, settings));
        tokio::select! {
            result = posted.as_mut() => result,
            () = until_stopped(stop) => {
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_millis(shutdown_timeout_ms)) => {}
                    () = until_stopped(hurry) => {}
                }
                drop(posted);
                tokio::time::sleep(Duration::from_millis(300)).await;
                Ok(json!({
                    "once": false,
                    "stopped": true,
                    "drained": true,
                    "idle": true,
                }))
            }
        }
    });
    rt.shutdown_timeout(crate::commands::runtime::ONE_SHOT_TEARDOWN);
    result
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
    post_on(&socket, command, request, settings).await
}

async fn post_on(
    socket: &Path,
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
) -> Result<Value, PostError> {
    let client = reqwest::Client::builder()
        .unix_socket(socket)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| {
            not_running(format!(
                "the Unix socket client could not be built: {error}"
            ))
        })?;
    let body = json!({
        "command": command.path(),
        "request": request,
        "settings": settings.overlay(),
        "client_pid": std::process::id(),
    });
    let response = client
        .post("http://localhost/ops/bdc")
        .json(&body)
        .send()
        .await
        .map_err(|error| {
            not_running(format!(
                "the daemon did not accept the Unix socket: {error}"
            ))
        })?;
    let text = response.text().await.map_err(|error| {
        PostError::Api(ApiError::internal(format!(
            "the daemon's reply could not be read: {error}"
        )))
    })?;
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        PostError::Api(ApiError::internal(format!(
            "the daemon's reply was not an envelope: {error}"
        )))
    })?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(value.get("data").cloned().unwrap_or(Value::Null));
    }
    let code = value
        .get("error")
        .and_then(|error| error.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let exit = if code.ends_with("USAGE") { 2 } else { 3 };
    let body = if text.ends_with('\n') {
        text
    } else {
        format!("{text}\n")
    };
    Err(PostError::Reported { exit, body })
}

async fn ensure_daemon(settings: &Settings) -> Result<PathBuf, PostError> {
    let socket = socket_path(settings);
    retire_previous(settings, &socket);
    if unix_connect(&socket) {
        note_pid_file(&socket);
        return Ok(socket);
    }
    let _ = fs::remove_file(&socket);
    let binary = daemon_binary()
        .ok_or_else(|| not_running("the bd-cache-daemon binary was not found beside bdc"))?;
    if !binary.is_file() {
        return Err(not_running(format!(
            "the bd-cache-daemon binary was not found at {}",
            binary.display()
        )));
    }
    let home = settings.repo.join(".beads").join("bd-cache-daemon");
    fs::create_dir_all(home.join("config"))
        .map_err(|error| not_running(format!("the daemon home could not be created: {error}")))?;
    fs::write(home.join("config").join("default.json"), DEFAULT_CONFIG)
        .map_err(|error| not_running(format!("the daemon config could not be written: {error}")))?;
    let mut child = Command::new(&binary);
    child
        .arg("--endpoint")
        .arg(format!("uds:{}", socket.display()))
        .current_dir(&home)
        .env_clear()
        .envs(forwarded_env(settings))
        .envs(bd_on_path(&home, settings))
        .env("XDG_RUNTIME_DIR", &home);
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
        not_running(format!(
            "the daemon could not be started from {}: {error}",
            binary.display()
        ))
    })?;
    let pid = child.id();
    crate::commands::signal::remember_daemon(pid);
    let pid = pid.to_string();
    let _ = fs::write(pid_path(&socket), &pid);
    let _ = fs::write(settings.repo.join(".beads").join("bd-cache.pid"), &pid);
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
            not_running(format!("the daemon process could not be polled: {error}"))
        })? {
            if let Some(mut err) = stderr {
                let _ = std::io::Read::read_to_string(&mut err, &mut stderr_text);
            }
            if let Some(reported) = startup_reported(&stderr_text) {
                return Err(reported);
            }
            return Err(not_running(format!(
                "the daemon exited {status} before accepting the Unix socket: {stderr_text}"
            )));
        }
        if started.elapsed() > LISTEN_TIMEOUT {
            let _ = child.kill();
            return Err(not_running(
                "the daemon did not accept the Unix socket before the start deadline",
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn startup_reported(stderr: &str) -> Option<PostError> {
    let line = stderr.lines().find(|line| !line.is_empty())?;
    let (code, rest) = line.split_once(' ')?;
    if !code.contains('.') {
        return None;
    }
    let (message, recovery) = match rest.split_once(" — ") {
        Some((message, recovery)) => (message.to_owned(), recovery.to_owned()),
        None => (rest.to_owned(), "inspect the daemon's stderr".to_owned()),
    };
    let kind = if code.ends_with("NO_DATABASE") || code.ends_with("NOT_FOUND") {
        ErrorKind::NotFound
    } else if code.ends_with("CONFIG_INVALID")
        || code.ends_with("USAGE")
        || code.ends_with("BAD_ARGS")
    {
        ErrorKind::InvalidInput
    } else if code.ends_with("NOT_CACHED") || code.ends_with("BD_UNAVAILABLE") {
        ErrorKind::Unavailable
    } else if code.ends_with("WRONG_DATABASE") {
        ErrorKind::Conflict
    } else {
        ErrorKind::Internal
    };
    let error = OpError::new(kind, ErrorCode::new_owned(code), message).with_suggestion(recovery);
    let body = serde_json::to_string(&Envelope::<Value>::failure(error)).ok()?;
    Some(PostError::Reported {
        exit: if code.ends_with("USAGE") { 2 } else { 3 },
        body: format!("{body}\n"),
    })
}

/// Puts `--bd` on `PATH` as `bd`, so the daemon's sync jobs spawn the same binary.
fn bd_on_path(home: &Path, settings: &Settings) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    let bd = Path::new(&settings.bd);
    if !bd.is_absolute() {
        return env;
    }
    let bin = home.join("bin");
    if fs::create_dir_all(&bin).is_err() {
        return env;
    }
    let link = bin.join("bd");
    let _ = fs::remove_file(&link);
    #[cfg(unix)]
    if std::os::unix::fs::symlink(bd, &link).is_err() {
        return env;
    }
    let rest = match std::env::var_os("PATH") {
        Some(path) => path.to_string_lossy().into_owned(),
        None => "/usr/bin:/bin".to_owned(),
    };
    env.insert("PATH".to_owned(), format!("{}:{rest}", bin.display()));
    env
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
    env.insert(
        "BD_CACHE_SETTINGS".to_owned(),
        serde_json::to_string(&Value::Object(settings.overlay()))
            .unwrap_or_else(|_| "{}".to_owned()),
    );
    env
}

fn socket_path(settings: &Settings) -> PathBuf {
    // macOS rejects a Unix socket path at SUN_LEN (104). A repository under
    // the temp directory is already past that, so the socket lives in /tmp.
    PathBuf::from(format!("/tmp/bdc-{}.sock", generation(settings)))
}

fn generation(settings: &Settings) -> u64 {
    let overlay = serde_json::to_string(&Value::Object(settings.overlay())).unwrap_or_default();
    let beads = match &settings.beads_dir_env {
        Some(dir) => PathBuf::from(dir),
        None => settings.repo.join(".beads"),
    };
    let toml = fs::read(beads.join("bd-cache.toml")).unwrap_or_default();
    fnv(&format!(
        "{}|{}|{overlay}|{}|{}",
        settings.repo.display(),
        settings.bd,
        fnv_bytes(&toml),
        env_fingerprint()
    ))
}

/// The client environment the daemon's children read. A later command that
/// adds a variable starts a new daemon, because the one already running
/// cannot see that variable.
fn env_fingerprint() -> u64 {
    let mut pairs: Vec<(String, String)> = std::env::vars().collect();
    pairs.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (key, value) in pairs {
        hash ^= fnv_bytes(key.as_bytes());
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        hash ^= fnv_bytes(value.as_bytes());
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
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
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(2) {
            if !crate::commands::signal::pid_alive(pid) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = fs::remove_file(socket);
    let _ = fs::write(key_path, current);
}

fn fnv_bytes(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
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
    std::os::unix::net::UnixStream::connect(socket).is_ok()
}

async fn until_stopped(flag: StopFlag) {
    loop {
        if flag.is_stopped() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn not_running(message: impl Into<String>) -> PostError {
    PostError::NotRunning(NotRunning {
        message: message.into(),
    })
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The envelope of a daemon the CLI never reached.
#[must_use]
pub(crate) fn not_running_envelope(message: &str) -> String {
    let mut details = Map::new();
    details.insert("retryable".to_owned(), json!(true));
    let error = OpError::new(
        ErrorKind::Unavailable,
        ErrorCode::new_owned(CODE_DAEMON_NOT_RUNNING),
        message,
    )
    .with_details(Value::Object(details))
    .with_suggestion("retry the command once the daemon can accept its Unix socket");
    let envelope = Envelope::<Value>::failure(error);
    format!(
        "{}\n",
        serde_json::to_string(&envelope).unwrap_or_else(|_| {
            "{\"version\":\"1\",\"ok\":false,\"data\":null,\"error\":{\"kind\":\"unavailable\",\"code\":\"DAEMON.NOT_RUNNING\",\"message\":\"the daemon is not running\",\"details\":{\"retryable\":true},\"suggested_action\":null}}".to_owned()
        })
    )
}
