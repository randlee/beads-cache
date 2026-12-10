//! Opens `Cache` by starting the daemon and posting over its Unix socket.
//!
//! A second `Cache()` for the same repository in this process is
//! `BD_CACHE.STORE_IN_USE` until the first is closed. This module does not
//! read `.beads/bd-cache.toml` itself, does not call `compose_tuned`, and
//! does not open the cache file.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bd_cache_api::Command;
use bd_cache_model::{CacheError, ScopeId};
use serde_json::{Value, json};

/// Explicit arguments that override `.beads/bd-cache.toml`, already validated.
#[derive(Debug, Default)]
pub(crate) struct Overrides {
    /// Replaces `cache_path`.
    pub(crate) cache_path: Option<PathBuf>,
    /// Replaces `scopes`.
    pub(crate) scopes: Option<Vec<ScopeId>>,
    /// Replaces `call_timeout_s`.
    pub(crate) call_timeout: Option<Duration>,
    /// Replaces `miss_fill_timeout_ms`.
    pub(crate) miss_fill_timeout: Option<Duration>,
    /// Replaces `max_attempts`.
    pub(crate) max_attempts: Option<u32>,
}

/// What kind of problem an [`OpenError::Config`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfigKind {
    /// `.beads/bd-cache.toml` is not valid.
    Parse,
    /// A `scopes` entry is not a phase name.
    Scope,
    /// An argument is invalid.
    Argument,
}

/// The `kind` attribute of an open failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenKind {
    /// A configuration problem.
    Config(ConfigKind),
    /// A path could not be read.
    Read,
}

impl From<ConfigKind> for OpenKind {
    fn from(kind: ConfigKind) -> Self {
        Self::Config(kind)
    }
}

impl OpenKind {
    /// The text of the `kind` attribute.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Config(ConfigKind::Parse) => "parse",
            Self::Config(ConfigKind::Scope) => "scope",
            Self::Config(ConfigKind::Argument) => "argument",
            Self::Read => "read",
        }
    }
}

/// Why `Cache()` did not open.
#[derive(Debug)]
pub(crate) enum OpenError {
    /// A bad argument or configuration value.
    Config {
        /// Which kind of configuration problem.
        kind: ConfigKind,
        /// The path the message names, when there is one.
        path: Option<PathBuf>,
        /// The message.
        text: String,
    },
    /// A path could not be read.
    Read {
        /// The path.
        path: PathBuf,
        /// The message.
        text: String,
        /// The OS error.
        source: std::io::Error,
    },
    /// The process already has this repository open, or the daemon refused.
    Cache(CacheError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config { text, .. } | Self::Read { text, .. } => formatter.write_str(text),
            Self::Cache(error) => write!(formatter, "{error}"),
        }
    }
}

/// A phase name that is not a scope id.
#[derive(Debug)]
pub(crate) struct PhaseError {
    phase: String,
}

impl fmt::Display for PhaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} is not a scope name", self.phase)
    }
}

/// Parses a phase name the way the 0.1 verbs do.
pub(crate) fn parse_phase(phase: &str) -> Result<ScopeId, PhaseError> {
    bd_cache_model::legacy_scope(phase).ok_or_else(|| PhaseError {
        phase: phase.to_owned(),
    })
}

/// One open handle: the socket, and the claim that a second `Cache()` sees.
pub(crate) struct Opened {
    /// Repository root.
    pub(crate) repo: PathBuf,
    /// Cache file the daemon opens. Python does not open it.
    pub(crate) cache_path: PathBuf,
    /// Unix socket of the daemon for this repository.
    socket: PathBuf,
    /// `bd` binary forwarded to the daemon.
    bd: String,
    /// Released on drop, which is `close()`.
    _hold: Hold,
}

impl fmt::Debug for Opened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Opened")
            .field("repo", &self.repo)
            .field("socket", &self.socket)
            .finish_non_exhaustive()
    }
}

impl Opened {
    /// Posts the original request JSON. The daemon calls `decode`.
    pub(crate) fn post(
        &self,
        command: Command,
        request: &Value,
    ) -> Result<Value, bd_cache_api::ApiError> {
        let socket = self.socket.clone();
        let body = json!({
            "command": command.path(),
            "request": request,
            "settings": {
                "bd": self.bd,
            },
            "client_pid": std::process::id(),
        });
        std::thread::spawn(move || post_on(&socket, &body))
            .join()
            .unwrap_or_else(|_| Err(bd_cache_api::ApiError::internal("the daemon post panicked")))
    }
}

struct Hold(PathBuf);

impl Drop for Hold {
    fn drop(&mut self) {
        if let Ok(mut open) = OPEN.lock() {
            open.remove(&self.0);
        }
    }
}

static OPEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

const DAEMON_CONFIG: &str = r#"{
  "database": "application.db",
  "logging": {"enableConsoleSink": true, "enableFileSink": false},
  "cron": {
    "max_schedule_rows": 10,
    "log_level": "all",
    "environment": {"allow_process": ["PATH", "HOME"]}
  }
}
"#;

/// Starts the daemon on first use and claims this repository in the process.
pub(crate) fn open(
    repo_root: &Path,
    bd_binary: &str,
    project_dir: Option<&Path>,
    overrides: Overrides,
) -> Result<Opened, OpenError> {
    let _ = project_dir;
    check_repo_root(repo_root)?;
    let repo = std::fs::canonicalize(repo_root).map_err(|error| OpenError::Read {
        path: repo_root.to_path_buf(),
        text: format!(
            "repo_root {} cannot be resolved: {error}",
            repo_root.display()
        ),
        source: error,
    })?;
    let hold = claim(&repo)?;
    let cache_path = overrides
        .cache_path
        .clone()
        .unwrap_or_else(|| repo.join(".beads").join("bd-cache.sqlite3"));
    let socket = socket_path(&repo, bd_binary, &overrides);
    ensure_daemon(&repo, bd_binary, &socket).map_err(|text| {
        OpenError::Cache(CacheError::StoreFailed {
            detail: text,
            source: None,
        })
    })?;
    Ok(Opened {
        repo,
        cache_path,
        socket,
        bd: bd_binary.to_owned(),
        _hold: hold,
    })
}

fn claim(repo: &Path) -> Result<Hold, OpenError> {
    let mut open = OPEN.lock().unwrap_or_else(|error| error.into_inner());
    if !open.insert(repo.to_path_buf()) {
        return Err(OpenError::Cache(CacheError::StoreInUse {
            detail: format!(
                "another Cache() in this process already has {} open",
                repo.display()
            ),
        }));
    }
    Ok(Hold(repo.to_path_buf()))
}

fn check_repo_root(path: &Path) -> Result<(), OpenError> {
    path.to_str().ok_or_else(|| OpenError::Config {
        kind: ConfigKind::Argument,
        path: None,
        text: format!("repo_root {} is not valid UTF-8", path.display()),
    })?;
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(OpenError::Config {
            kind: ConfigKind::Argument,
            path: Some(path.to_path_buf()),
            text: format!("repo_root {} is not a directory", path.display()),
        }),
        Err(error) => Err(OpenError::Read {
            path: path.to_path_buf(),
            text: format!("repo_root {} cannot be read: {error}", path.display()),
            source: error,
        }),
    }
}

fn socket_path(repo: &Path, bd: &str, overrides: &Overrides) -> PathBuf {
    let overlay = serde_json::to_string(&overlay_json(overrides)).unwrap_or_default();
    let toml = std::fs::read(repo.join(".beads").join("bd-cache.toml")).unwrap_or_default();
    let generation = fnv(&format!(
        "{}|{bd}|{overlay}|{}",
        repo.display(),
        fnv_bytes(&toml)
    ));
    PathBuf::from(format!("/tmp/bdc-{generation}.sock"))
}

fn overlay_json(overrides: &Overrides) -> Value {
    let mut map = serde_json::Map::new();
    if let Some(path) = &overrides.cache_path {
        map.insert("cache_path".to_owned(), json!(path));
    }
    if let Some(scopes) = &overrides.scopes {
        map.insert(
            "scopes".to_owned(),
            json!(scopes.iter().map(ToString::to_string).collect::<Vec<_>>()),
        );
    }
    if let Some(timeout) = overrides.call_timeout {
        map.insert("call_timeout_s".to_owned(), json!(timeout.as_secs()));
    }
    if let Some(timeout) = overrides.miss_fill_timeout {
        map.insert(
            "miss_fill_timeout_ms".to_owned(),
            json!(timeout.as_millis() as u64),
        );
    }
    if let Some(attempts) = overrides.max_attempts {
        map.insert("max_attempts".to_owned(), json!(attempts));
    }
    Value::Object(map)
}

fn ensure_daemon(repo: &Path, bd: &str, socket: &Path) -> Result<(), String> {
    if unix_connect(socket) {
        return Ok(());
    }
    let _ = std::fs::remove_file(socket);
    let binary = daemon_binary()
        .ok_or_else(|| "the bd-cache-daemon binary was not found beside this module".to_owned())?;
    let home = repo.join(".beads").join("bd-cache-daemon");
    std::fs::create_dir_all(home.join("config")).map_err(|error| error.to_string())?;
    std::fs::write(home.join("config").join("default.json"), DAEMON_CONFIG)
        .map_err(|error| error.to_string())?;
    let mut child = ProcessCommand::new(&binary);
    child
        .arg("--endpoint")
        .arg(format!("uds:{}", socket.display()))
        .current_dir(&home)
        .env_clear()
        .envs(std::env::vars().filter(|(key, _)| {
            !key.starts_with("BD_CACHE__") && key != "BD_CACHE_SETTINGS" && key != "BD_CACHE_REPO"
        }))
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &home)
        .env("BD_CACHE_REPO", repo)
        .env("BD_CACHE_BD", bd)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = child
        .spawn()
        .map_err(|error| format!("the daemon did not start: {error}"))?;
    let started = Instant::now();
    loop {
        if unix_connect(socket) {
            return Ok(());
        }
        if child.try_wait().ok().flatten().is_some() {
            return Err("the daemon exited before accepting the Unix socket".to_owned());
        }
        if started.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            return Err(
                "the daemon did not accept the Unix socket before the start deadline".to_owned(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn unix_connect(socket: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(socket).is_ok()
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
    parent.parent().and_then(|grand| {
        let debug = grand.join("bd-cache-daemon");
        debug.is_file().then_some(debug)
    })
}

fn post_on(socket: &Path, body: &Value) -> Result<Value, bd_cache_api::ApiError> {
    let client = reqwest::Client::builder()
        .unix_socket(socket)
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|error| {
            bd_cache_api::ApiError::internal(format!(
                "the Unix socket client could not be built: {error}"
            ))
        })?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            bd_cache_api::ApiError::internal(format!("cannot start a tokio runtime: {error}"))
        })?;
    runtime.block_on(async {
        let response = client
            .post("http://localhost/ops/bdc")
            .json(body)
            .send()
            .await
            .map_err(|error| {
                bd_cache_api::ApiError::internal(format!(
                    "the daemon did not accept the Unix socket: {error}"
                ))
            })?;
        let text = response.text().await.map_err(|error| {
            bd_cache_api::ApiError::internal(format!(
                "the daemon's reply could not be read: {error}"
            ))
        })?;
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            bd_cache_api::ApiError::internal(format!(
                "the daemon's reply was not an envelope: {error}"
            ))
        })?;
        if value.get("ok").and_then(Value::as_bool) == Some(true) {
            return Ok(value.get("data").cloned().unwrap_or(Value::Null));
        }
        let code = value
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("BD_CACHE.INTERNAL");
        let message = value
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("the daemon returned a failed envelope");
        Err(bd_cache_api::ApiError::internal(format!(
            "{code}: {message}"
        )))
    })
}

fn fnv(text: &str) -> u64 {
    fnv_bytes(text.as_bytes())
}

fn fnv_bytes(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
