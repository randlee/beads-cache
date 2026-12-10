//! Daemon client. `bdc` starts the daemon on first use and posts the original
//! request JSON. The daemon calls `bd_cache_api::decode`.
//!
//! Unix production posts on the generation's Unix socket. Windows posts to
//! the `127.0.0.1` port the daemon publishes beside that socket. A start that
//! never accepts is `DAEMON.NOT_RUNNING` (kind `unavailable`, retryable, exit
//! 3). That outcome is not an [`ApiError`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use bd_cache_api::{
    ApiError, Command as ApiCommand, SocketParts, canonical_json, classify_code,
    daemon_executable_name, daemon_socket_path,
};
#[cfg(windows)]
use bd_cache_api::{daemon_endpoint_file, loopback_endpoint};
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
    /// The process exited before the endpoint accepted a connection.
    ExitedEarly,
    /// The endpoint was not accepting when the start deadline passed.
    StartTimeout,
    /// The request was sent and the reply did not arrive.
    RequestFailedAfterSend,
    /// The endpoint could not be connected.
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
                "retry the command once the daemon can accept its endpoint"
            }
        }
    }
}

/// The CLI never reached a daemon on its endpoint.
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
    shutdown_timeout: Duration,
) -> Result<Value, PostError> {
    let rt = crate::commands::runtime::runtime().map_err(PostError::Api)?;
    let stop = signals.stop().clone();
    let hurry = signals.hurry().clone();
    let result = rt.block_on(async {
        // Ctrl-Break reaches this process. The handler records it as SIGINT
        // so the wait below ends, the grace period runs, and the daemon is
        // stopped. Without it the default handler kills this process first.
        #[cfg(windows)]
        let _console = crate::commands::signal::console_stop(signals);
        let link = ensure_daemon(settings).await?;
        eprintln!("worker started");
        // The scheduler runs on the daemon worker. This post only starts
        // it and returns. It is not held open for the life of the run, so
        // the 600s one-shot timeout does not apply. The process then waits
        // for the stop signal locally.
        let posted = post_on(
            &link,
            command,
            request,
            settings,
            Some(LISTEN_TIMEOUT),
            false,
        )
        .await?;
        if posted.get("started").and_then(Value::as_bool) != Some(true) {
            return Ok(posted);
        }
        until_stopped(stop).await;
        // Stop new runs now. The one already in flight keeps its bd call
        // until the grace period ends and this process signals the daemon.
        // A run that started during the wait would be cancelled at that
        // signal and recorded as a failure.
        let _ = post_on(
            &link,
            command,
            request,
            settings,
            Some(LISTEN_TIMEOUT),
            true,
        )
        .await;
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
    let link = ensure_daemon(settings).await?;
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
    post_on(
        &link,
        command,
        request,
        settings,
        Some(REQUEST_TIMEOUT),
        false,
    )
    .await
}

/// Where a post goes. Unix production uses the socket. Windows uses the
/// published `127.0.0.1` port. The TCP variant is also compiled for Unix
/// crate tests while debug assertions are on, so `cargo test` can post
/// through the Windows client. A Unix release binary and `cargo test
/// --release` do not include it.
#[derive(Clone, Debug)]
enum Link {
    #[cfg(unix)]
    Unix(PathBuf),
    #[cfg(any(windows, all(test, debug_assertions)))]
    Tcp(std::net::SocketAddr),
}

async fn post_on(
    link: &Link,
    command: ApiCommand,
    request: &Value,
    settings: &Settings,
    timeout: Option<Duration>,
    hold_schedules: bool,
) -> Result<Value, PostError> {
    let (client, url) = http_target(link, timeout)?;
    let mut settings_value = settings.overlay().to_value();
    if hold_schedules && let Some(object) = settings_value.as_object_mut() {
        object.insert("hold_schedules".to_owned(), Value::Bool(true));
    }
    let body = json!({
        "command": command.path(),
        "request": request,
        "settings": settings_value,
        "client_pid": std::process::id(),
    });
    let response = client.post(url).json(&body).send().await.map_err(|error| {
        let message = format!("the daemon did not accept its endpoint: {error}");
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

fn http_target(
    link: &Link,
    timeout: Option<Duration>,
) -> Result<(reqwest::Client, String), PostError> {
    let mut builder = reqwest::Client::builder();
    let url = match link {
        #[cfg(unix)]
        Link::Unix(socket) => {
            builder = builder.unix_socket(socket.as_path());
            "http://localhost/ops/bdc".to_owned()
        }
        #[cfg(any(windows, all(test, debug_assertions)))]
        Link::Tcp(addr) => format!("http://{addr}/ops/bdc"),
    };
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    let client = builder.build().map_err(|error| {
        start_failed(
            StartCause::Connect,
            format!("the daemon client could not be built: {error}"),
        )
    })?;
    Ok((client, url))
}

async fn ensure_daemon(settings: &Settings) -> Result<Link, PostError> {
    let socket = socket_path(settings);
    retire_previous(settings, &socket);
    if let Some(link) = probe_link(&socket) {
        note_pid_file(&socket);
        return Ok(link);
    }
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&socket);
    }
    #[cfg(windows)]
    {
        let _ = fs::remove_file(daemon_endpoint_file(&socket));
    }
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
    write_daemon_config(&home)?;
    let mut child = Command::new(&binary);
    child
        .arg("--endpoint")
        .arg(spawn_endpoint(&socket))
        .current_dir(&home)
        .env_clear()
        .envs(forwarded_env(settings))
        .envs(bd_on_path(&home, settings)?)
        .env("XDG_RUNTIME_DIR", &home)
        .env("BD_CACHE_SOCKET", &socket);
    #[cfg(windows)]
    child.env("BD_CACHE_ENDPOINT_FILE", daemon_endpoint_file(&socket));
    // A client's HOME is what hook and Python children keep. The daemon's
    // own directory is only the fallback when the client has none.
    if std::env::var_os("HOME").is_none() {
        child.env("HOME", &home);
    }
    child
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Ctrl-Break is addressed to a process group. This pid is that group's id,
    // so a later Ctrl-Break stops this daemon without `TerminateProcess`.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP);
    }
    // posix_spawn keeps every descriptor the client still has open. One of
    // those is the pipe `bdc`'s parent is reading, so that parent never sees
    // EOF. Drop them after stdio is in place. Windows `CreateProcess` inherits
    // every handle whose inherit bit is set, including those same pipes.
    // `Child::wait_with_output` reads both to EOF before it waits, so a daemon
    // that stays up would leave that read with no completion. Clear the bit
    // on the standard handles. The pipes created for this child stay
    // inheritable; the parent's do not.
    #[cfg(windows)]
    stop_inheriting_stdio();
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `pre_exec` runs in the forked child, before `exec`.
        // `fcntl(F_GETFD)` and `close` are async-signal-safe and allocate
        // nothing. `rustix::io::close` on the linux_raw backend debug-asserts
        // that `close` returned 0. A descriptor that is not open returns
        // EBADF, which is in `-4095..0`, and that assert aborts the child
        // before `exec`. Probe first and close only a descriptor that is open.
        unsafe {
            child.pre_exec(|| {
                for fd in 3..1024 {
                    if libc::fcntl(fd, libc::F_GETFD) >= 0 {
                        rustix::io::close(fd);
                    }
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
    wait_for_link(socket, child).await
}

/// Clears the inherit bit on this process's standard handles.
///
/// `CreateProcess` copies every inheritable handle into the child. The
/// parent's stdout and stderr are the pipes its own parent is reading.
#[cfg(windows)]
fn stop_inheriting_stdio() {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

    for handle in [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ] {
        if handle.is_null() {
            continue;
        }
        // SAFETY: `handle` is one of this process's standard handles and was
        // not skipped as null. The call only clears `HANDLE_FLAG_INHERIT`.
        // It does not close the handle or read any caller memory.
        let _ = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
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

fn probe_link(socket: &Path) -> Option<Link> {
    #[cfg(unix)]
    {
        unix_connect(socket).then(|| Link::Unix(socket.to_path_buf()))
    }
    #[cfg(windows)]
    {
        let text = fs::read_to_string(daemon_endpoint_file(socket)).ok()?;
        let addr = loopback_endpoint(&text)?;
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(200))
            .ok()
            .map(|_stream| Link::Tcp(addr))
    }
}

async fn wait_for_link(socket: PathBuf, mut child: std::process::Child) -> Result<Link, PostError> {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let started = Instant::now();
    let mut stderr_text = String::new();
    loop {
        if let Some(link) = probe_link(&socket) {
            // The child stays up for the next command. Its pipes are dropped
            // here; the process itself is not waited.
            drop(stdout);
            drop(stderr);
            return Ok(link);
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
                format!("the daemon exited {status} before accepting its endpoint: {stderr_text}"),
            ));
        }
        if started.elapsed() > LISTEN_TIMEOUT {
            let _ = child.kill();
            return Err(start_failed(
                StartCause::StartTimeout,
                "the daemon did not accept its endpoint before the start deadline",
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn startup_reported(stderr: &str) -> Option<PostError> {
    let line = stderr.lines().find(|line| line.starts_with("ENVELOPE "))?;
    let error = line.strip_prefix("ENVELOPE ")?;
    let value: Value = serde_json::from_str(error).ok()?;
    let code = value
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let (kind, exit) = classify_code(code);
    let body = envelope_with_kind(&value, kind);
    Some(PostError::Reported { exit, body })
}

/// The daemon's envelope, with `kind` taken from `classify_code`.
fn envelope_with_kind(value: &Value, kind: bd_cache_api::ErrorKind) -> String {
    let mut value = value.clone();
    if let Some(fields) = value.get_mut("error").and_then(Value::as_object_mut) {
        fields.insert("kind".to_owned(), Value::String(kind.as_str().to_owned()));
    }
    let text = serde_json::to_string(&value).unwrap_or_else(|_| value.to_string());
    if text.ends_with('\n') {
        text
    } else {
        format!("{text}\n")
    }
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

/// Puts `--bd` on `PATH` as `bd`, so the daemon's sync jobs spawn the same binary.
///
/// An absolute `--bd` is a symlink `bin/bd` on Unix and a file copy `bin/bd.exe`
/// on Windows. That directory is first on `PATH` (`:` on Unix, `;` on Windows).
/// A failure to place it is `DAEMON.NOT_RUNNING`. The daemon does not fall back
/// to a different `bd` on `PATH`.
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
    let placed = bin.join(placed_bd_name());
    let _ = fs::remove_file(&placed);
    place_absolute_bd(bd, &placed)?;
    env.insert("PATH".to_owned(), path_with_bd_bin(&bin));
    Ok(env)
}

/// `bd` on Unix, `bd.exe` on Windows. The daemon spawns `bd`; Windows resolves
/// that name to the `.exe` file.
fn placed_bd_name() -> &'static str {
    #[cfg(windows)]
    {
        "bd.exe"
    }
    #[cfg(unix)]
    {
        "bd"
    }
}

fn place_absolute_bd(bd: &Path, placed: &Path) -> Result<(), PostError> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(bd, placed).map_err(|error| {
            start_failed(
                StartCause::UnwritableHome,
                format!(
                    "--bd {} could not be linked at {}: {error}",
                    bd.display(),
                    placed.display()
                ),
            )
        })
    }
    #[cfg(windows)]
    {
        // A new file, not a symlink. `fs::copy` creates the destination.
        fs::copy(bd, placed).map(|_| ()).map_err(|error| {
            start_failed(
                StartCause::UnwritableHome,
                format!(
                    "--bd {} could not be copied to {}: {error}",
                    bd.display(),
                    placed.display()
                ),
            )
        })
    }
}

fn path_with_bd_bin(bin: &Path) -> String {
    let sep = if cfg!(windows) { ';' } else { ':' };
    format!("{}{sep}{}", bin.display(), path_rest())
}

fn path_rest() -> String {
    if let Some(path) = std::env::var_os("PATH") {
        return path.to_string_lossy().into_owned();
    }
    #[cfg(unix)]
    {
        "/usr/bin:/bin".to_owned()
    }
    #[cfg(windows)]
    {
        std::env::var_os("SYSTEMROOT")
            .map(|root| {
                let mut path = PathBuf::from(root);
                path.push("System32");
                path.to_string_lossy().into_owned()
            })
            .unwrap_or_default()
    }
}

/// Writes the daemon's `config/default.json`, including `instance_root`.
///
/// sc-transport otherwise asks for `LOCALAPPDATA` on Windows and for
/// `XDG_RUNTIME_DIR` or `HOME` on Unix. The CLI already uses `home` as that
/// runtime base (`XDG_RUNTIME_DIR`), so the instance root is `<home>/bd-cache`,
/// the same path the Unix default builds. The daemon does not need the
/// caller's profile variables.
fn write_daemon_config(home: &Path) -> Result<(), PostError> {
    let mut config: Value = serde_json::from_str(DEFAULT_CONFIG).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!("the daemon config could not be read: {error}"),
        )
    })?;
    let Some(object) = config.as_object_mut() else {
        return Err(start_failed(
            StartCause::UnwritableHome,
            "the daemon config is not a JSON object",
        ));
    };
    let root = home.join("bd-cache");
    object.insert(
        "instance_root".to_owned(),
        Value::String(root.to_string_lossy().into_owned()),
    );
    let text = serde_json::to_string_pretty(&config).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!("the daemon config could not be encoded: {error}"),
        )
    })?;
    fs::write(home.join("config").join("default.json"), text).map_err(|error| {
        start_failed(
            StartCause::UnwritableHome,
            format!("the daemon config could not be written: {error}"),
        )
    })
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
        // `kill` is not on a PATH of `:/usr/bin`. Stop the recorded pid and
        // wait until it is gone before the new listener is bound.
        stop_recorded_pid(pid);
    }
    let _ = fs::remove_file(socket);
    let _ = fs::write(key_path, current);
}

/// Stops the daemon recorded for the previous generation.
///
/// Unix sends `SIGTERM`, waits out sc-runtime's 30s drain plus its 1s
/// backstop, then `SIGKILL`. Windows calls `TerminateProcess` on that pid
/// and uses the same wait, then tries once more if it is still alive. Either
/// way the caller binds the next listener only after this returns.
fn stop_recorded_pid(pid: u32) {
    crate::commands::signal::terminate_pid(pid);
    let started = Instant::now();
    let bound = Duration::from_secs(31);
    while started.elapsed() < bound {
        if !crate::commands::signal::pid_alive(pid) {
            return;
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
    let sibling = parent.join(daemon_executable_name());
    if sibling.is_file() {
        return Some(sibling);
    }
    if let Some(grand) = parent.parent() {
        let debug = grand.join(daemon_executable_name());
        if debug.is_file() {
            return Some(debug);
        }
    }
    Some(sibling)
}

#[cfg(unix)]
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
        let usage_line = r#"ENVELOPE {"ok":false,"error":{"kind":"internal","code":"CLI.USAGE","message":"the arguments were refused"}}"#;
        let usage = match startup_reported(usage_line) {
            Some(PostError::Reported { exit, body }) => (exit, body),
            _ => (-1, String::new()),
        };
        assert_eq!(usage.0, 2);
        assert!(
            usage.1.contains("\"kind\":\"invalid_input\""),
            "{}",
            usage.1
        );
        let store_line = r#"ENVELOPE {"ok":false,"error":{"kind":"internal","code":"BD_CACHE.NO_DATABASE","message":"the repository has no database"}}"#;
        let (exit, body) = match startup_reported(store_line) {
            Some(PostError::Reported { exit, body }) => (exit, body),
            _ => (-1, String::new()),
        };
        assert_eq!(exit, 3);
        assert!(body.contains("BD_CACHE.NO_DATABASE"), "{body}");
        assert!(startup_reported("BD_CACHE.NO_DATABASE the repository has no database").is_none());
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

    /// The recorded pid is stopped, and the caller only continues once that
    /// process is gone. Unix uses `SIGTERM` (then `SIGKILL` if it is still
    /// there). Windows uses `TerminateProcess` inside the same wait.
    #[test]
    fn a_recorded_pid_is_gone_before_the_next_listener_would_bind() -> Result<(), String> {
        let pid = spawn_detached_sleeper()?;
        let _cleanup = KillIfLeft { pid };
        assert!(
            crate::commands::signal::pid_alive(pid),
            "the recorded process should be running"
        );
        stop_recorded_pid(pid);
        assert!(
            !crate::commands::signal::pid_alive(pid),
            "the recorded process should be gone before the next listener binds"
        );
        Ok(())
    }

    /// `cfg(any(windows, all(test, debug_assertions)))` compiles the TCP client.
    /// This test is off when debug assertions are off, so the release latency
    /// job does not bind `127.0.0.1`.
    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn a_loopback_tcp_post_uses_the_windows_client() -> Result<(), String> {
        let endpoint: sc_transport::Endpoint = "tcp:127.0.0.1:0"
            .parse()
            .map_err(|error: sc_transport::TransportError| error.to_string())?;
        let listener = sc_transport::bind(&endpoint)
            .await
            .map_err(|error| error.to_string())?;
        let bound = listener
            .local_endpoint()
            .map_err(|error| error.to_string())?;
        let addr = match bound {
            sc_transport::Endpoint::Tcp(addr) => addr,
            other => return Err(format!("local_endpoint was not tcp: {other}")),
        };
        assert_eq!(addr.ip(), std::net::Ipv4Addr::LOCALHOST);
        assert_ne!(addr.port(), 0);
        let serve = tokio::spawn(async move {
            use axum::serve::Listener as _;
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut listener = listener;
            let (mut stream, _peer) = listener.accept().await;
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            let body = br#"{"ok":true,"data":{"posted":true}}"#;
            let header = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            stream
                .write_all(header.as_bytes())
                .await
                .map_err(|error| error.to_string())?;
            stream
                .write_all(body)
                .await
                .map_err(|error| error.to_string())?;
            Ok::<(), String>(())
        });
        let settings = crate::config::resolve(
            &crate::config::Flags::default(),
            &std::collections::BTreeMap::new(),
        )
        .map_err(|error| error.to_string())?;
        let data = post_on(
            &Link::Tcp(addr),
            ApiCommand::CacheStatus,
            &json!({}),
            &settings,
            Some(Duration::from_secs(5)),
            false,
        )
        .await
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(data.get("posted").and_then(Value::as_bool), Some(true));
        serve.await.map_err(|error| error.to_string())??;
        Ok(())
    }

    /// Stops a sleeper the test spawned if `stop_recorded_pid` did not.
    struct KillIfLeft {
        pid: u32,
    }

    impl Drop for KillIfLeft {
        fn drop(&mut self) {
            if crate::commands::signal::pid_alive(self.pid) {
                crate::commands::signal::kill_pid(self.pid);
            }
        }
    }

    fn spawn_detached_sleeper() -> Result<u32, String> {
        #[cfg(unix)]
        {
            let output = std::process::Command::new("/bin/bash")
                .args(["-c", "sleep 60 >/dev/null 2>&1 & disown; echo $!"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .parse::<u32>()
                .map_err(|error| error.to_string())
        }
        #[cfg(windows)]
        {
            let child = std::process::Command::new("ping")
                .args(["-n", "60", "127.0.0.1"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|error| error.to_string())?;
            let pid = child.id();
            // Dropping `Child` does not stop the process. The retiring CLI is
            // not the daemon's parent, so this test does not wait on it either.
            drop(child);
            Ok(pid)
        }
    }

    /// A child that outlives this process must not hold its stdout. The
    /// parent's `wait_with_output` reads that pipe to EOF before it waits, so
    /// an inherited handle never lets the read finish.
    #[cfg(windows)]
    #[test]
    fn a_live_child_does_not_keep_stdout_open() -> Result<(), String> {
        if std::env::var_os("BD_CACHE_INHERIT_PROBE").is_some() {
            let pid_path =
                std::env::var("BD_CACHE_INHERIT_PID").map_err(|error| error.to_string())?;
            super::stop_inheriting_stdio();
            let child = std::process::Command::new("ping")
                .args(["-n", "30", "127.0.0.1"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|error| error.to_string())?;
            let pid = child.id();
            if let Err(error) = std::fs::write(&pid_path, pid.to_string()) {
                crate::commands::signal::kill_pid(pid);
                return Err(error.to_string());
            }
            // Dropping `Child` does not stop the process. The parent checks
            // that its stdout still closes while this sleeper is alive.
            drop(child);
            return Ok(());
        }

        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let pid_path = dir.path().join("pid");
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let child = std::process::Command::new(exe)
            .arg("a_live_child_does_not_keep_stdout_open")
            .env("BD_CACHE_INHERIT_PROBE", "1")
            .env("BD_CACHE_INHERIT_PID", &pid_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        let probe = child.id();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(child.wait_with_output());
        });
        let waited = receiver.recv_timeout(Duration::from_secs(5));
        if let Ok(text) = std::fs::read_to_string(&pid_path)
            && let Ok(pid) = text.trim().parse::<u32>()
        {
            crate::commands::signal::kill_pid(pid);
        }
        let output = match waited {
            Ok(output) => output.map_err(|error| error.to_string())?,
            Err(error) => {
                crate::commands::signal::kill_pid(probe);
                let _ = receiver.recv_timeout(Duration::from_secs(2));
                return Err(format!(
                    "stdout stayed open while the child still ran: {error}"
                ));
            }
        };
        if !output.status.success() {
            return Err(format!(
                "probe exited {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        if !pid_path.is_file() {
            return Err("the probe never started a child".to_owned());
        }
        Ok(())
    }

    /// An absolute `--bd` is the file the daemon will spawn: a symlink named
    /// `bd` on Unix, a copy named `bd.exe` on Windows, and that directory is
    /// first on `PATH`.
    #[test]
    fn an_absolute_bd_is_placed_first_on_path() -> Result<(), String> {
        let root = tempfile::tempdir().map_err(|error| error.to_string())?;
        let source = root.path().join("chosen-bd");
        std::fs::write(&source, b"the chosen bd").map_err(|error| error.to_string())?;
        let home = root.path().join("daemon-home");
        std::fs::create_dir_all(&home).map_err(|error| error.to_string())?;
        let settings = crate::config::resolve(
            &crate::config::Flags {
                repo: Some(root.path().display().to_string()),
                bd: Some(source.display().to_string()),
                ..crate::config::Flags::default()
            },
            &std::collections::BTreeMap::new(),
        )
        .map_err(|error| error.to_string())?;
        let env = bd_on_path(&home, &settings).map_err(|error| format!("{error:?}"))?;
        let bin = home.join("bin");
        let sep = if cfg!(windows) { ';' } else { ':' };
        let path = env.get("PATH").ok_or("PATH was not set")?;
        let prefix = format!("{}{sep}", bin.display());
        assert!(
            path.starts_with(&prefix),
            "the placed bd must come before any other PATH entry, got {path}"
        );
        let placed = bin.join(placed_bd_name());
        #[cfg(unix)]
        {
            let target = std::fs::read_link(&placed).map_err(|error| error.to_string())?;
            assert_eq!(target, source);
            assert!(
                std::fs::symlink_metadata(&placed)
                    .map_err(|error| error.to_string())?
                    .file_type()
                    .is_symlink()
            );
        }
        #[cfg(windows)]
        {
            let meta = std::fs::symlink_metadata(&placed).map_err(|error| error.to_string())?;
            assert!(meta.is_file());
            assert!(!meta.file_type().is_symlink());
            let copied = std::fs::read(&placed).map_err(|error| error.to_string())?;
            assert_eq!(copied, b"the chosen bd");
        }
        Ok(())
    }

    /// The spawned daemon gets an instance root under its home, so it does not
    /// need `LOCALAPPDATA` or `HOME`.
    #[test]
    fn the_daemon_config_names_an_instance_root_under_its_home() -> Result<(), String> {
        let root = tempfile::tempdir().map_err(|error| error.to_string())?;
        let home = root.path().join("daemon-home");
        std::fs::create_dir_all(home.join("config")).map_err(|error| error.to_string())?;
        write_daemon_config(&home).map_err(|error| format!("{error:?}"))?;
        let text = std::fs::read_to_string(home.join("config").join("default.json"))
            .map_err(|error| error.to_string())?;
        let value: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let written = value
            .get("instance_root")
            .and_then(Value::as_str)
            .ok_or("instance_root was not written")?;
        assert_eq!(Path::new(written), home.join("bd-cache"));
        assert_eq!(
            value.get("database").and_then(Value::as_str),
            Some("application.db")
        );
        Ok(())
    }
}
