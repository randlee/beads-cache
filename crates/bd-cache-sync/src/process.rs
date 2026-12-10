//! Rust spawn for a hook or interpreter check.
//!
//! Registry sc-cron 0.5.0 does not export `process::supervise`. The child
//! leads its own process group on Unix and a job object on Windows. Dropping
//! the future, or the expiry future completing, kills that tree. On Windows
//! the job also dies with this process, so a daemon stopped with
//! `TerminateProcess` does not leave the hook or script behind.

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
    /// Kept so the job outlives the child.
    #[cfg(windows)]
    tree: sc_bd_cli::process_tree::ProcessTree,
}

impl Drop for KillGuard {
    fn drop(&mut self) {
        if self.armed {
            self.kill();
        }
    }
}

impl KillGuard {
    /// Kills the process group (Unix) or the job (Windows).
    fn kill(&self) {
        #[cfg(unix)]
        {
            let _ = sc_bd_cli::process_group::kill(self.pid);
        }
        #[cfg(windows)]
        {
            let _ = self.pid;
            self.tree.kill();
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = self;
        }
    }

    /// The child finished. Do not kill it, and on Windows do not kill a
    /// process it left behind when the job handle closes.
    fn disarm(&mut self) {
        self.armed = false;
        #[cfg(windows)]
        self.tree.release();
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

struct Spawned {
    child: Child,
    #[cfg(windows)]
    tree: sc_bd_cli::process_tree::ProcessTree,
}

fn spawn_child(spec: &ChildSpec<'_>) -> io::Result<Spawned> {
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
        Ok(Spawned {
            child: command.spawn()?,
        })
    }
    #[cfg(windows)]
    {
        let (child, tree) = sc_bd_cli::process_tree::ProcessTree::spawn(&mut command)?;
        Ok(Spawned { child, tree })
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(Spawned {
            child: command.spawn()?,
        })
    }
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
    let Spawned {
        mut child,
        #[cfg(windows)]
        tree,
    } = spawn_child(spec)?;
    let pid = child.id();
    let mut guard = KillGuard {
        pid,
        armed: true,
        #[cfg(windows)]
        tree,
    };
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
            // A normal exit must not take a grandchild with it.
            guard.disarm();
            Some(joined.map_err(io::Error::other)??)
        }
        () = &mut expiry => {
            guard.kill();
            // Leave kill-on-close set so a descendant still in the job dies
            // when the guard is dropped, including if this process is then
            // terminated outright.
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

#[cfg(all(test, unix))]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::{ChildEnv, ChildSpec, supervise};

    #[tokio::test]
    async fn expiry_kills_the_child_and_its_grandchild() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let grandchild = dir.path().join("gc.pid");
        let leader = dir.path().join("child.pid");
        let script = format!(
            "sleep 30 & echo $! > '{}'; echo $$ > '{}'; wait",
            grandchild.display(),
            leader.display()
        );
        let spec = ChildSpec {
            program: Path::new("/bin/sh"),
            args: vec!["-c".into(), script.into()],
            cwd: dir.path(),
            input: b"",
            env: ChildEnv::Inherit,
        };
        let grandchild_file = grandchild.clone();
        let leader_file = leader.clone();
        let expiry = async move {
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                let both = std::fs::read_to_string(&grandchild_file)
                    .ok()
                    .is_some_and(|text| !text.trim().is_empty())
                    && std::fs::read_to_string(&leader_file)
                        .ok()
                        .is_some_and(|text| !text.trim().is_empty());
                if both || Instant::now() >= until {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        let captured = supervise(&spec, 1024, expiry)
            .await
            .map_err(|error| error.to_string())?;
        assert!(
            captured.status.is_none(),
            "the deadline did not kill the child"
        );
        let grandchild_pid = pid_file(&grandchild)?;
        let leader_pid = pid_file(&leader)?;
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let alive = [grandchild_pid, leader_pid]
                .into_iter()
                .any(|pid| process_runs(pid));
            if !alive {
                return Ok(());
            }
            if Instant::now() >= until {
                return Err(format!(
                    "these outlived the kill: child {leader_pid} grandchild {grandchild_pid}"
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn pid_file(path: &Path) -> Result<u32, String> {
        std::fs::read_to_string(path)
            .map_err(|error| error.to_string())?
            .trim()
            .parse()
            .map_err(|error: std::num::ParseIntError| error.to_string())
    }

    fn process_runs(pid: u32) -> bool {
        std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .is_ok_and(|output| {
                let stat = String::from_utf8_lossy(&output.stdout);
                let stat = stat.trim();
                !stat.is_empty() && !stat.starts_with('Z')
            })
    }
}
