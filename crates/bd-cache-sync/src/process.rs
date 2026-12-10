//! Rust spawn for a hook or interpreter check.
//!
//! Registry sc-cron 0.5.0 does not export `process::supervise`. The child
//! leads its own process group. Dropping the future, or the expiry future
//! completing, kills that group.

use std::ffi::OsString;
use std::future::Future;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

/// What the child inherits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ChildEnv {
    /// The child inherits this process's environment.
    #[default]
    Inherit,
    /// The environment is cleared except `keep`, then `set` is applied.
    Only {
        /// Variables kept from this process, by exact name.
        keep: Vec<OsString>,
        /// Variables set after `keep`.
        set: Vec<(OsString, OsString)>,
    },
}

/// What to run.
#[derive(Debug)]
pub struct ChildSpec<'a> {
    /// The program.
    pub program: &'a Path,
    /// Its arguments.
    pub args: Vec<OsString>,
    /// Its working directory.
    pub cwd: &'a Path,
    /// Written to stdin, which is then closed.
    pub input: &'a [u8],
    /// Its environment.
    pub env: ChildEnv,
}

/// A private temporary working directory, removed on drop.
#[derive(Debug)]
pub struct TempCwd(tempfile::TempDir);

impl TempCwd {
    /// Creates the directory with mode `0700` on Unix.
    ///
    /// # Errors
    ///
    /// The directory could not be created.
    pub fn new() -> io::Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder.prefix("bd-cache-child-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        builder.tempdir().map(Self)
    }

    /// The directory.
    #[must_use]
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

/// Bytes kept from one pipe, and whether the cap was hit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capped {
    /// The bytes kept.
    pub bytes: Vec<u8>,
    /// Whether more bytes arrived than were kept.
    pub truncated: bool,
}

/// What a finished or killed child left behind.
#[derive(Debug)]
pub struct Captured {
    /// The exit status, or `None` when the child was killed at `expiry`.
    pub status: Option<ExitStatus>,
    /// Stdout, up to the cap.
    pub stdout: Capped,
    /// Stderr, up to the cap.
    pub stderr: Capped,
}

struct KillGuard {
    pid: u32,
    armed: bool,
}

impl Drop for KillGuard {
    fn drop(&mut self) {
        if self.armed {
            kill_tree(self.pid);
        }
    }
}

fn kill_tree(pid: u32) {
    #[cfg(unix)]
    {
        let _ = sc_bd_cli::process_group::kill(pid);
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
    }
}

fn read_capped(mut pipe: impl Read, cap: usize) -> io::Result<Capped> {
    let mut bytes = Vec::new();
    let mut buf = [0_u8; 8192];
    let mut truncated = false;
    loop {
        match pipe.read(&mut buf) {
            Ok(0) => break,
            Err(error) => return Err(error),
            Ok(n) => {
                let room = cap.saturating_sub(bytes.len());
                let take = n.min(room);
                bytes.extend_from_slice(&buf[..take]);
                truncated |= take < n;
            }
        }
    }
    Ok(Capped { bytes, truncated })
}

fn spawn_child(spec: &ChildSpec<'_>) -> io::Result<Child> {
    let mut command = Command::new(spec.program);
    command
        .args(&spec.args)
        .current_dir(spec.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let ChildEnv::Only { keep, set } = &spec.env {
        command.env_clear();
        for name in keep {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.envs(set.iter().map(|(key, value)| (key, value)));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    command.spawn()
}

/// Spawns `spec` and waits until it exits or `expiry` completes.
///
/// # Errors
///
/// The process could not be spawned, or waiting for it failed.
pub async fn supervise(
    spec: &ChildSpec<'_>,
    cap: usize,
    expiry: impl Future<Output = ()>,
) -> io::Result<Captured> {
    let mut child = spawn_child(spec)?;
    let pid = child.id();
    let mut guard = KillGuard { pid, armed: true };
    let mut stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let input = spec.input.to_vec();
    // Both pipes are drained at once. Reading one to EOF before the other
    // deadlocks a child that fills the unread pipe (the stderr flood).
    let stdout_task =
        stdout.map(|pipe| tokio::task::spawn_blocking(move || read_capped(pipe, cap)));
    let stderr_task =
        stderr.map(|pipe| tokio::task::spawn_blocking(move || read_capped(pipe, cap)));
    let wait_task = tokio::task::spawn_blocking(move || -> io::Result<ExitStatus> {
        if let Some(mut stdin) = stdin.take() {
            let _ = stdin.write_all(&input);
        }
        drop(stdin);
        child.wait()
    });
    tokio::pin!(expiry);
    tokio::pin!(wait_task);
    let status = tokio::select! {
        joined = &mut wait_task => {
            guard.armed = false;
            Some(joined.map_err(io::Error::other)??)
        }
        () = &mut expiry => {
            kill_tree(pid);
            guard.armed = false;
            let _ = wait_task.await.map_err(io::Error::other)??;
            None
        }
    };
    let stdout = join_capped(stdout_task).await?;
    let stderr = join_capped(stderr_task).await?;
    Ok(Captured {
        status,
        stdout,
        stderr,
    })
}

async fn join_capped(
    task: Option<tokio::task::JoinHandle<io::Result<Capped>>>,
) -> io::Result<Capped> {
    match task {
        Some(task) => task.await.map_err(io::Error::other)?,
        None => Ok(Capped::default()),
    }
}
