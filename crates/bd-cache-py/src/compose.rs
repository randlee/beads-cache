//! Opens `Cache` by starting the daemon and posting to it.
//!
//! Unix production uses the generation's Unix socket. Windows uses the
//! `127.0.0.1` port the daemon publishes beside that socket.
//!
//! A second `Cache()` for the same repository in this process is
//! `BD_CACHE.STORE_IN_USE` until the first is closed. This module does not
//! read `.beads/bd-cache.toml` itself, does not call `compose_tuned`, and
//! does not open the cache file.

use std::collections::BTreeSet;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use std::time::Instant;

use bd_cache_api::{
    Command, SettingsOverlay, SocketParts, canonical_json, classify_code, daemon_executable_name,
    daemon_socket_path, millis_of,
};
#[cfg(windows)]
use bd_cache_api::{daemon_endpoint_file, loopback_endpoint};
use bd_cache_model::{CacheError, ConfigOrigin, ScopeId};
use serde_json::{Map, Value, json};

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
    /// Generation socket. On Windows the published port lives beside it.
    socket: PathBuf,
    /// `bd` binary forwarded to the daemon.
    bd: String,
    /// Settings overlay, the same object hashed into the socket name.
    overlay: Value,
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
    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    /// Posts the original request JSON. The daemon calls `decode`.
    pub(crate) fn post(
        &self,
        command: Command,
        request: &Value,
    ) -> Result<Value, bd_cache_api::ApiError> {
        self.post_with(command, request, &Value::Null)
    }

    /// Posts `request` with extra settings merged over the overlay.
    ///
    /// `sync_alert` has no contract command. The verb rides in `settings`,
    /// which `decode` does not see, and the request stays `{}`.
    pub(crate) fn post_with(
        &self,
        command: Command,
        request: &Value,
        extra: &Value,
    ) -> Result<Value, bd_cache_api::ApiError> {
        let socket = self.socket.clone();
        let mut settings = match &self.overlay {
            Value::Object(map) => map.clone(),
            _ => Map::new(),
        };
        settings.insert("bd".to_owned(), json!(self.bd));
        if let Some(extra) = extra.as_object() {
            for (key, value) in extra {
                settings.insert(key.clone(), value.clone());
            }
        }
        let body = json!({
            "command": command.path(),
            "request": request,
            "settings": settings,
            "client_pid": std::process::id(),
        });
        std::thread::spawn(move || post_on(&socket, &body))
            .join()
            .unwrap_or_else(|_| Err(bd_cache_api::ApiError::internal("the daemon post panicked")))
    }
}

struct Hold {
    /// Canonical repository plus the requested cache file. Two files in one
    /// repository are two handles; a second open of one file is refused.
    key: String,
    /// The daemon this process started. Dropped handles stop it so a later
    /// open with different settings can take the instance lock.
    child: Option<std::process::Child>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            stop_child(child);
        }
        // Recover a poisoned lock. Leaving the repository claimed would make
        // every later `Cache()` in this process `STORE_IN_USE`.
        let mut open = OPEN.lock().unwrap_or_else(|error| error.into_inner());
        open.remove(&self.key);
    }
}

/// SIGTERM, then the runtime drain, then SIGKILL. An idle daemon exits on the
/// first signal; the wait is the bound, not a sleep.
fn stop_child(mut child: std::process::Child) {
    #[cfg(unix)]
    {
        if let Ok(raw) = i32::try_from(child.id())
            && let Some(pid) = rustix::process::Pid::from_raw(raw)
        {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        }
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(31) {
            if child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if let Ok(raw) = i32::try_from(child.id())
            && let Some(pid) = rustix::process::Pid::from_raw(raw)
        {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// One claim per repository in this process (ADR-PY-0003).
///
/// The daemon holds the file. This mutex only stops two handles in one
/// process from talking to that file as if each owned it. A poisoned lock is
/// recovered in [`Hold`]'s drop and in [`claim`].
static OPEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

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
    check_repo_root(repo_root)?;
    let repo = std::fs::canonicalize(repo_root).map_err(|error| OpenError::Read {
        path: repo_root.to_path_buf(),
        text: format!(
            "repo_root {} cannot be resolved: {error}",
            repo_root.display()
        ),
        source: error,
    })?;
    let project = match project_dir {
        Some(path) => match std::fs::canonicalize(path) {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(OpenError::Config {
                    kind: ConfigKind::Argument,
                    path: Some(path.to_path_buf()),
                    text: format!("project_dir {} does not resolve", path.display()),
                });
            }
            Err(_) => path.to_path_buf(),
        },
        None => repo.clone(),
    };
    let beads_raw = std::env::var_os("BEADS_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let beads_abs = match &beads_raw {
        Some(value) => match std::path::absolute(value) {
            Ok(path) => Some(path),
            Err(error) => {
                return Err(OpenError::Cache(CacheError::NoDatabase {
                    detail: format!(
                        "cannot make BEADS_DIR {} absolute against the working directory: {error}",
                        value.display()
                    ),
                    source: None,
                }));
            }
        },
        None => None,
    };
    let toml_path = beads_raw.as_ref().map_or_else(
        || repo.join(".beads").join("bd-cache.toml"),
        |dir| dir.join("bd-cache.toml"),
    );
    check_config(&toml_path)?;
    let mut hold = claim(&repo, overrides.cache_path.as_deref())?;
    let overlay = overlay_json(&overrides);
    let computed = socket_path(&repo, bd_binary, &overlay, beads_raw.as_deref());
    let (socket, child) = attach_or_start(
        &repo,
        bd_binary,
        &computed,
        &overlay,
        &project,
        beads_abs.as_deref(),
    )?;
    hold.child = child;
    let status = post_on(
        &socket,
        &json!({
            "command": "cache status",
            "request": {},
            "settings": { "bd": bd_binary },
            "client_pid": std::process::id(),
        }),
    )
    .map_err(open_from_api)?;
    let cache_path = status
        .get("cache_path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_default();
    Ok(Opened {
        repo,
        cache_path,
        socket,
        bd: bd_binary.to_owned(),
        overlay,
        _hold: hold,
    })
}

fn claim(repo: &Path, cache_path: Option<&Path>) -> Result<Hold, OpenError> {
    let key = match cache_path {
        Some(path) => format!("{}\0{}", repo.display(), path.display()),
        None => repo.display().to_string(),
    };
    let mut open = OPEN.lock().unwrap_or_else(|error| error.into_inner());
    if !open.insert(key.clone()) {
        return Err(OpenError::Cache(CacheError::StoreInUse {
            detail: format!(
                "another Cache() in this process already has {} open",
                repo.display()
            ),
        }));
    }
    Ok(Hold { key, child: None })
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
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(OpenError::Config {
            kind: ConfigKind::Argument,
            path: Some(path.to_path_buf()),
            text: format!("repo_root {} does not resolve", path.display()),
        }),
        Err(error) => Err(OpenError::Read {
            path: path.to_path_buf(),
            text: format!("repo_root {} cannot be read: {error}", path.display()),
            source: error,
        }),
    }
}

fn socket_path(repo: &Path, bd: &str, overlay: &Value, beads_env: Option<&Path>) -> PathBuf {
    let overlay_json = canonical_json(overlay);
    let beads = beads_env.map_or_else(|| repo.join(".beads"), PathBuf::from);
    let toml = std::fs::read(beads.join("bd-cache.toml")).unwrap_or_default();
    let env: Vec<(String, String)> = std::env::vars().collect();
    daemon_socket_path(&SocketParts {
        repo,
        bd,
        beads_dir: beads_env,
        overlay_json: &overlay_json,
        toml_bytes: &toml,
        env: &env,
    })
}

fn check_config(path: &Path) -> Result<(), OpenError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(OpenError::Read {
                path: path.to_path_buf(),
                text: format!("cannot read {}: {error}", path.display()),
                source: error,
            });
        }
    };
    if bytes.is_empty() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&bytes);
    let config =
        bd_cache_model::RepoConfig::from_toml(&text).map_err(|error| OpenError::Config {
            kind: ConfigKind::Parse,
            path: Some(path.to_path_buf()),
            text: error.to_string(),
        })?;
    config
        .configured_scopes()
        .map_err(|error| OpenError::Config {
            kind: ConfigKind::Scope,
            path: Some(path.to_path_buf()),
            text: error.to_string(),
        })?;
    Ok(())
}

fn attach_or_start(
    repo: &Path,
    bd: &str,
    socket: &Path,
    overlay: &Value,
    project_dir: &Path,
    beads_dir: Option<&Path>,
) -> Result<(PathBuf, Option<std::process::Child>), OpenError> {
    #[cfg(unix)]
    if let Some(given) = std::env::var_os("BD_CACHE_SOCKET") {
        let given = PathBuf::from(given);
        if unix_connect(&given) {
            return Ok((given, None));
        }
    }
    let child = ensure_daemon(repo, bd, socket, overlay, project_dir, beads_dir)
        .map_err(|text| OpenError::Cache(startup_cache(&text)))?;
    Ok((socket.to_path_buf(), child))
}

fn overlay_json(overrides: &Overrides) -> Value {
    SettingsOverlay {
        cache_path: overrides.cache_path.clone(),
        scopes: overrides
            .scopes
            .as_ref()
            .map(|scopes| scopes.iter().map(ToString::to_string).collect()),
        call_timeout_s: None,
        call_timeout_ms: overrides.call_timeout.map(millis_of),
        miss_fill_timeout_ms: overrides.miss_fill_timeout.map(millis_of),
        max_attempts: overrides.max_attempts,
    }
    .to_value()
}

/// `default.json` plus `instance_root` under the daemon home.
///
/// The path is `<home>/bd-cache`, which is what Unix gets from
/// `XDG_RUNTIME_DIR=<home>`. Windows then does not need `LOCALAPPDATA`.
fn daemon_config(home: &Path) -> Result<String, String> {
    let mut config: Value =
        serde_json::from_str(DAEMON_CONFIG).map_err(|error| error.to_string())?;
    let Some(object) = config.as_object_mut() else {
        return Err("the daemon config is not a JSON object".to_owned());
    };
    let root = home.join("bd-cache");
    object.insert(
        "instance_root".to_owned(),
        Value::String(root.to_string_lossy().into_owned()),
    );
    serde_json::to_string_pretty(&config).map_err(|error| error.to_string())
}

fn daemon_home(repo: &Path, socket: &Path) -> PathBuf {
    let name = socket.file_name().unwrap_or(std::ffi::OsStr::new("daemon"));
    repo.join(".beads").join("bd-cache-daemon").join(name)
}

fn ensure_daemon(
    repo: &Path,
    bd: &str,
    socket: &Path,
    overlay: &Value,
    project_dir: &Path,
    beads_dir: Option<&Path>,
) -> Result<Option<std::process::Child>, String> {
    if endpoint_ready(socket) {
        return Ok(None);
    }
    if let Some(parent) = socket.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(socket);
    }
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(daemon_endpoint_file(socket));
    }
    let binary = daemon_binary().ok_or_else(|| {
        "DAEMON.NOT_RUNNING the bd-cache-daemon binary was not found beside this module — build bd-cache-daemon"
            .to_owned()
    })?;
    let home = daemon_home(repo, socket);
    std::fs::create_dir_all(home.join("config")).map_err(|error| error.to_string())?;
    std::fs::write(
        home.join("config").join("default.json"),
        daemon_config(&home)?,
    )
    .map_err(|error| error.to_string())?;
    let stderr_path = home.join("startup.err");
    let stderr = File::create(&stderr_path).map_err(|error| error.to_string())?;
    let mut child = ProcessCommand::new(&binary);
    child
        .arg("--endpoint")
        .arg(spawn_endpoint(socket))
        .current_dir(&home)
        .env_clear()
        .envs(std::env::vars().filter(|(key, _)| {
            !key.starts_with("BD_CACHE__") && key != "BD_CACHE_SETTINGS" && key != "BD_CACHE_REPO"
        }))
        .env("XDG_RUNTIME_DIR", &home)
        .env("BD_CACHE_REPO", repo)
        .env("BD_CACHE_BD", bd)
        .env("BD_CACHE_SOCKET", socket)
        .env("BD_CACHE_PROJECT_DIR", project_dir)
        .env("BD_CACHE_SETTINGS", canonical_json(overlay))
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    child.env("BD_CACHE_ENDPOINT_FILE", daemon_endpoint_file(socket));
    if let Some(dir) = beads_dir {
        child.env("BEADS_DIR", dir);
    }
    if std::env::var_os("HOME").is_none() {
        child.env("HOME", &home);
    }
    let mut child = child
        .spawn()
        .map_err(|error| format!("DAEMON.NOT_RUNNING the daemon did not start: {error}"))?;
    let started = Instant::now();
    loop {
        if endpoint_ready(socket) {
            return Ok(Some(child));
        }
        if child.try_wait().ok().flatten().is_some() {
            let text = std::fs::read_to_string(&stderr_path).unwrap_or_default();
            return Err(startup_text(&text));
        }
        if started.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            return Err(
                "DAEMON.NOT_RUNNING the daemon did not accept its endpoint before the start deadline"
                    .to_owned(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn spawn_endpoint(socket: &Path) -> String {
    #[cfg(unix)]
    {
        format!("uds:{}", socket.display())
    }
    #[cfg(windows)]
    {
        let _ = socket;
        "tcp:127.0.0.1:0".to_owned()
    }
}

fn endpoint_ready(socket: &Path) -> bool {
    #[cfg(unix)]
    {
        unix_connect(socket)
    }
    #[cfg(windows)]
    {
        let Ok(text) = std::fs::read_to_string(daemon_endpoint_file(socket)) else {
            return false;
        };
        let Some(addr) = loopback_endpoint(&text) else {
            return false;
        };
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
    }
}

#[cfg(unix)]
fn unix_connect(socket: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(socket).is_ok()
}

fn daemon_binary() -> Option<PathBuf> {
    if let Some(from_env) = std::env::var_os("BD_CACHE_DAEMON") {
        let path = PathBuf::from(from_env);
        return path.is_file().then_some(path);
    }
    if let Some(found) = daemon_beside_exe() {
        return Some(found);
    }
    built_for_tests()
}

#[cfg(all(test, unix))]
fn built_for_tests() -> Option<PathBuf> {
    build_daemon_for_tests()
}

#[cfg(not(all(test, unix)))]
fn built_for_tests() -> Option<PathBuf> {
    None
}

fn daemon_beside_exe() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    let sibling = parent.join(daemon_executable_name());
    if sibling.is_file() {
        return Some(sibling);
    }
    parent.parent().and_then(|grand| {
        let debug = grand.join(daemon_executable_name());
        debug.is_file().then_some(debug)
    })
}

/// Builds the daemon into a target directory that is not this test's, so the
/// package lock is not taken twice.
#[cfg(all(test, unix))]
fn build_daemon_for_tests() -> Option<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.parent()?.parent()?;
    let out = workspace.join("target").join("py-daemon");
    let built = out.join("debug").join("bd-cache-daemon");
    if built.is_file() {
        return Some(built);
    }
    let cargo = std::env::var_os("CARGO")?;
    let status = ProcessCommand::new(cargo)
        .args(["build", "-p", "bd-cache-daemon", "--bin", "bd-cache-daemon"])
        .current_dir(workspace)
        .env("CARGO_TARGET_DIR", &out)
        .status()
        .ok()?;
    status
        .success()
        .then_some(built)
        .filter(|path| path.is_file())
}

/// Asks the daemon to kill the on-demand tick's hook and release its lease.
///
/// The tick request itself stays open, so a vanished client (`kill -9`) is
/// still the only path that leaves the lease until it expires.
pub(crate) fn abort_tick(socket: &Path) -> Result<Value, bd_cache_api::ApiError> {
    post_on(
        socket,
        &json!({
            "command": "cache status",
            "request": {},
            "settings": { "abort_tick": true },
            "client_pid": std::process::id(),
        }),
    )
}

fn post_on(socket: &Path, body: &Value) -> Result<Value, bd_cache_api::ApiError> {
    let (client, url) = http_target(socket)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            bd_cache_api::ApiError::internal(format!("cannot start a tokio runtime: {error}"))
        })?;
    runtime.block_on(async {
        let response = client.post(url).json(body).send().await.map_err(|error| {
            daemon_unavailable(format!("the daemon did not accept its endpoint: {error}"))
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
        Err(envelope_error(&value))
    })
}

fn http_target(socket: &Path) -> Result<(reqwest::Client, String), bd_cache_api::ApiError> {
    #[cfg(unix)]
    {
        let client = reqwest::Client::builder()
            .unix_socket(socket)
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|error| {
                bd_cache_api::ApiError::internal(format!(
                    "the Unix socket client could not be built: {error}"
                ))
            })?;
        Ok((client, "http://localhost/ops/bdc".to_owned()))
    }
    #[cfg(windows)]
    {
        let text = std::fs::read_to_string(daemon_endpoint_file(socket)).map_err(|error| {
            daemon_unavailable(format!(
                "the daemon did not publish its loopback endpoint: {error}"
            ))
        })?;
        let addr = loopback_endpoint(&text)
            .ok_or_else(|| daemon_unavailable("the published endpoint is not 127.0.0.1"))?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|error| {
                bd_cache_api::ApiError::internal(format!(
                    "the loopback client could not be built: {error}"
                ))
            })?;
        Ok((client, format!("http://{addr}/ops/bdc")))
    }
}

fn daemon_unavailable(message: impl Into<String>) -> bd_cache_api::ApiError {
    bd_cache_api::ApiError::from_envelope(
        Some("unavailable"),
        "DAEMON.NOT_RUNNING",
        message,
        Map::new(),
        Some("start the cache daemon and retry".to_owned()),
    )
}

fn envelope_error(value: &Value) -> bd_cache_api::ApiError {
    let code = value
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("BD_CACHE.INTERNAL");
    let message = value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("the daemon returned a failed envelope");
    let kind = value.pointer("/error/kind").and_then(Value::as_str);
    let details = value
        .pointer("/error/details")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let suggestion = value
        .pointer("/error/suggested_action")
        .and_then(Value::as_str)
        .map(str::to_owned);
    bd_cache_api::ApiError::from_envelope(kind, code, message, details, suggestion)
}

fn open_from_api(error: bd_cache_api::ApiError) -> OpenError {
    OpenError::Cache(startup_cache(&format!(
        "{} {}",
        error.code(),
        error.message()
    )))
}

/// The daemon's one stderr line, as `{code} {message}`.
///
/// A failure before the socket accepts is `ENVELOPE {json}`. The code and
/// message in that JSON are what [`startup_cache`] classifies. A line that is
/// already `{code} {message}` is kept.
fn startup_text(text: &str) -> String {
    let line = text
        .lines()
        .next()
        .unwrap_or("the daemon exited before accepting its endpoint");
    let Some(body) = line.strip_prefix("ENVELOPE ") else {
        return line.to_owned();
    };
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return line.to_owned();
    };
    let code = value
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("BD_CACHE.STORE_FAILED");
    let message = value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("");
    format!("{code} {message}")
}

fn startup_cache(text: &str) -> CacheError {
    let code = text.split_whitespace().next().unwrap_or("");
    let (kind, _) = classify_code(code);
    let _ = kind;
    match code {
        "BD_CACHE.NO_DATABASE" => CacheError::NoDatabase {
            detail: text.to_owned(),
            source: None,
        },
        "BD_CACHE.WRONG_DATABASE" => CacheError::WrongDatabase {
            detail: text.to_owned(),
        },
        "BD_CACHE.CONFIG_INVALID" => CacheError::ConfigInvalid {
            detail: text.to_owned(),
            origin: ConfigOrigin::ConfigScope,
        },
        "DAEMON.NOT_RUNNING" | "BD_CACHE.BD_UNAVAILABLE" => CacheError::BdUnavailable {
            detail: text.to_owned(),
            source: None,
        },
        _ => CacheError::StoreFailed {
            detail: text.to_owned(),
            source: None,
        },
    }
}

#[cfg(test)]
mod startup_line_tests {
    use super::{startup_cache, startup_text};

    #[test]
    fn an_envelope_keeps_the_typed_startup_code() {
        let missing = startup_text(
            r#"ENVELOPE {"error":{"code":"BD_CACHE.NO_DATABASE","message":"metadata.json has no project"}}"#,
        );
        let error = startup_cache(&missing);
        assert_eq!(error.code(), "BD_CACHE.NO_DATABASE");
        assert!(error.fix().contains("BEADS_DIR"), "{}", error.fix());
        let changed = startup_text(
            r#"ENVELOPE {"error":{"code":"BD_CACHE.WRONG_DATABASE","message":"project changed"}}"#,
        );
        assert_eq!(startup_cache(&changed).code(), "BD_CACHE.WRONG_DATABASE");
        let plain = startup_text(
            "DAEMON.NOT_RUNNING the cache daemon listens on a Unix socket, which this operating system does not provide",
        );
        assert_eq!(startup_cache(&plain).code(), "BD_CACHE.BD_UNAVAILABLE");
    }

    #[test]
    fn the_daemon_config_names_an_instance_root_under_its_home() -> Result<(), String> {
        let home = std::path::Path::new("/tmp/daemon-home");
        let text = super::daemon_config(home)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let written = value
            .get("instance_root")
            .and_then(serde_json::Value::as_str)
            .ok_or("instance_root was not written")?;
        assert_eq!(std::path::Path::new(written), home.join("bd-cache"));
        Ok(())
    }
}
