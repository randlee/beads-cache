//! bdc's handling of `SIGTERM`, `SIGINT` and `SIGHUP` (RSH-001, ADR-CLI-0005),
#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        unused_variables,
        reason = "Unix signal installation is unused on Windows; a recorded daemon pid is stopped with TerminateProcess"
    )
)]
//! and of Ctrl-C and Ctrl-Break for `cron run` on Windows (REQ-BDC-0730).
//!
//! Every `bd` child leads its own process group, so a signal sent to bdc (or to
//! the terminal's foreground group) never reaches it. Left to the default
//! action, bdc would die and leave the `bd` (and a `dolt` it started) running,
//! with no project lock held. So on Unix [`install`] takes over the three
//! signals before any command runs. A signal is handled by [`Signals`]:
//!
//! 1. its number is recorded (the first one's; a later one never replaces it);
//! 2. the command's [`StopFlag`] is set: `cache tick` and `sync use-python`
//!    stop between steps and kill a running hook's or script's process tree,
//!    and `cache cron run` starts no new run;
//! 3. every bounded `bd` call is asked to stop ([`sc_bd_cli::shutdown::request`]:
//!    a running child's process group is killed and reaped exactly as on a
//!    timeout, and the project locks are released by the call's normal
//!    return). The daemon this process started gets the same signal, because
//!    those calls run there — at once for every command but `cache cron run`,
//!    which defers
//!    it ([`Signals::defer_bd_kill`]): its runs in flight, their bd calls
//!    included, get up to `--shutdown-timeout-ms`, and only when that expires
//!    are the bd calls stopped ([`Signals::kill_bd`]) and the trees killed
//!    (Rand's ruling 5, REQ-BDC-0730). A repeated signal during that grace
//!    period (Ctrl-C twice) means "stop now": it stops the bd calls and kills
//!    the runs' trees at once, as the expiry does ([`Signals::hurry`]);
//! 4. the command unwinds normally: it writes its envelope, and
//!    [`run_process`](crate::run_process) exits with `128 + signal` (143 for
//!    `SIGTERM`), the shell's convention for a signal death.
//!
//! The signals are received by `signal-hook`'s iterator on a thread of its
//! own, so no code of ours runs in signal context. On Linux the `bd` child
//! also gets `PR_SET_PDEATHSIG` (see [`sc_bd_cli::bounded`]). On Windows,
//! where there are no such signals, `cron run` registers Ctrl-C and
//! Ctrl-Break itself ([`console_stop`]), recorded as `SIGINT` (exit 130).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

#[cfg(windows)]
use sc_beads::logging::tracing;

/// A flag a command watches. A signal sets it; the command reads it.
#[derive(Debug, Clone, Default)]
pub(crate) struct StopFlag {
    stopped: Arc<AtomicBool>,
}

impl StopFlag {
    /// Sets the flag.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    /// Whether [`stop`](Self::stop) has run.
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

/// `SIGTERM`'s number on every Unix: the default stop signal.
const SIGTERM: i32 = 15;

/// The exit code of a process stopped by `signal`: `128 + signal`.
///
/// A recorded signal that is not a positive number (a request without one) is
/// reported as `SIGTERM`'s 143.
#[must_use]
pub(crate) fn exit_code(signal: i32) -> u8 {
    let signal = if signal > 0 { signal } else { SIGTERM };
    u8::try_from(128 + signal).unwrap_or(128 + 15)
}

/// What the process's signals did: the flag the command watches, the flag a
/// repeated signal sets during `cron run`'s grace period, the first signal's
/// number, and whether `bd` calls are stopped at once (module docs).
#[derive(Debug, Clone, Default)]
pub(crate) struct Signals {
    stop: StopFlag,
    hurry: StopFlag,
    first: Arc<AtomicI32>,
    defer: Arc<AtomicBool>,
}

impl Signals {
    /// No signal yet.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The flag a signal sets.
    #[must_use]
    pub(crate) fn stop(&self) -> &StopFlag {
        &self.stop
    }

    /// The first signal received, if any.
    #[must_use]
    pub(crate) fn first(&self) -> Option<i32> {
        match self.first.load(Ordering::SeqCst) {
            0 => None,
            n => Some(n),
        }
    }

    /// The flag a repeated signal sets while `cron run` defers the `bd` kill:
    /// the grace period ends at once (module docs).
    #[must_use]
    pub(crate) fn hurry(&self) -> &StopFlag {
        &self.hurry
    }

    /// Handles `signal` (module docs, steps 1 to 3).
    pub(crate) fn received(&self, signal: i32) {
        self.received_with(signal, || self.kill_bd());
    }

    /// [`received`](Self::received) with the `bd` kill given, so a test does
    /// not set the process-wide request.
    fn received_with(&self, signal: i32, kill_bd: impl Fn()) {
        let first = self
            .first
            .compare_exchange(0, signal.max(1), Ordering::SeqCst, Ordering::SeqCst)
            .is_ok();
        self.stop.stop();
        if !self.defer.load(Ordering::SeqCst) {
            kill_bd();
        } else if !first {
            // A repeated signal in the grace period: stop now, as the expiry would.
            kill_bd();
            self.hurry.stop();
        }
    }

    /// From now on a signal leaves the `bd` calls running: `cron run` stops
    /// them itself when its shutdown timeout expires ([`Signals::kill_bd`]).
    pub(crate) fn defer_bd_kill(&self) {
        self.defer.store(true, Ordering::SeqCst);
    }

    /// Asks every bounded `bd` call to stop, as the first signal would.
    ///
    /// The calls run in the daemon, so that process is signaled too.
    pub(crate) fn kill_bd(&self) {
        sc_bd_cli::shutdown::request(self.first().unwrap_or(SIGTERM));
        signal_daemon();
    }
}

/// The daemon `bdc` started or reused for this process. `0` means none.
static DAEMON_PID: AtomicU32 = AtomicU32::new(0);

/// Remembers `pid` so a later signal can stop the `bd` calls it is running.
pub(crate) fn remember_daemon(pid: u32) {
    if pid != 0 {
        DAEMON_PID.store(pid, Ordering::SeqCst);
    }
}

/// Stops the remembered daemon the way a Unix `SIGTERM` does.
///
/// Unix sends `SIGTERM`. Windows sends Ctrl-Break to the daemon's process
/// group (the daemon is started with `CREATE_NEW_PROCESS_GROUP`, so its pid
/// is that group's id). The daemon's handler sets the shutdown flag; the
/// in-flight hook is killed and `TickLease::release` deletes the holder
/// before this process exits. `TerminateProcess` skips that release, so it
/// is only the fallback when the console event cannot be delivered.
pub(crate) fn signal_daemon() {
    let pid = DAEMON_PID.load(Ordering::SeqCst);
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    terminate_pid(pid);
    #[cfg(windows)]
    if !windows_process::ctrl_break(pid) {
        terminate_pid(pid);
    }
}

/// Sends `SIGKILL` to `pid` without searching `PATH`.
///
/// Retirement uses this after the runtime drain bound, when `SIGTERM` left
/// the previous daemon holding the instance lock. On Windows the hard stop
/// is `TerminateProcess`, the same call as [`terminate_pid`]: a process that
/// is still alive after the first call is tried once more.
pub(crate) fn kill_pid(pid: u32) {
    #[cfg(unix)]
    {
        let Ok(raw) = i32::try_from(pid) else {
            return;
        };
        let Some(pid) = rustix::process::Pid::from_raw(raw) else {
            return;
        };
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
    }
    #[cfg(windows)]
    {
        windows_process::terminate(pid);
    }
}

/// Sends `SIGTERM` to `pid` without searching `PATH`.
///
/// A client whose `PATH` is `:/usr/bin` has no `kill` binary. Retirement and
/// the signal handler still have to reach the daemon that holds the instance lock.
/// On Windows there is no `SIGTERM` for that daemon, so this is `TerminateProcess`
/// on the recorded pid.
pub(crate) fn terminate_pid(pid: u32) {
    #[cfg(unix)]
    {
        let Ok(raw) = i32::try_from(pid) else {
            return;
        };
        let Some(pid) = rustix::process::Pid::from_raw(raw) else {
            return;
        };
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
    }
    #[cfg(windows)]
    {
        windows_process::terminate(pid);
    }
}

/// Whether `pid` exists. A missing process is not alive.
///
/// On Windows a process that has exited is not alive. One that cannot be
/// opened (`ERROR_ACCESS_DENIED`) is still treated as alive, so retirement
/// does not bind a second daemon while the first one is up.
pub(crate) fn pid_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(raw) = i32::try_from(pid) else {
            return false;
        };
        let Some(pid) = rustix::process::Pid::from_raw(raw) else {
            return false;
        };
        rustix::process::test_kill_process(pid).is_ok()
    }
    #[cfg(windows)]
    {
        windows_process::alive(pid)
    }
}

/// `TerminateProcess` / `GetExitCodeProcess` for the pid a previous generation
/// wrote. Unix retirement does not use this module.
#[cfg(windows)]
mod windows_process {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
        TerminateProcess,
    };

    /// `GetExitCodeProcess` returns this while the process has not exited.
    const STILL_ACTIVE: u32 = 259;
    /// `OpenProcess` failed because the process exists and this caller may not open it.
    const ERROR_ACCESS_DENIED: i32 = 5;

    /// Ctrl-Break for `pid`'s process group. `false` when it was not delivered.
    pub(super) fn ctrl_break(pid: u32) -> bool {
        use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        // SAFETY: both arguments are integers. `pid` is the process-group id
        // of a daemon started with `CREATE_NEW_PROCESS_GROUP`. The call writes
        // no caller memory. A zero return means the group was not signaled.
        unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid) != 0 }
    }

    pub(super) fn terminate(pid: u32) {
        if pid == 0 || pid == std::process::id() {
            return;
        }
        let Ok(handle) = open_process(pid, PROCESS_TERMINATE) else {
            return;
        };
        // SAFETY: `handle` is a live process handle this function owns. The call
        // takes that handle and an exit code; it reads no caller memory.
        let _ = unsafe { TerminateProcess(handle.as_raw_handle(), 1) };
    }

    pub(super) fn alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        let handle = match open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION) {
            Ok(handle) => handle,
            // The process exists and this caller may not open it.
            Err(error) => return error.raw_os_error() == Some(ERROR_ACCESS_DENIED),
        };
        let mut code = 0u32;
        // SAFETY: `handle` is a live process handle this function owns. `code`
        // is a writable `u32` that outlives the call.
        let ok = unsafe { GetExitCodeProcess(handle.as_raw_handle(), &raw mut code) };
        ok == 0 || code == STILL_ACTIVE
    }

    fn open_process(pid: u32, access: u32) -> std::io::Result<OwnedHandle> {
        // SAFETY: `OpenProcess` reads no caller memory. A null handle is failure
        // and is not closed. A non-null handle is owned by the `OwnedHandle` below.
        let raw = unsafe { OpenProcess(access, 0, pid) };
        if raw.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `OpenProcess` just returned this handle and no other owner has it.
        Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
    }
}

/// The signals bdc stops on.
#[cfg(unix)]
pub(crate) const SIGNALS: [i32; 3] = [
    signal_hook::consts::SIGTERM,
    signal_hook::consts::SIGINT,
    signal_hook::consts::SIGHUP,
];

/// Takes over [`SIGNALS`] for the rest of the process: each one goes to
/// [`Signals::received`]. Unix only: the caller is cfg-gated, so other
/// platforms have no such function at all.
///
/// # Errors
///
/// The OS error when a handler cannot be registered or the receiving thread
/// cannot be started; the signals then keep their default action.
#[cfg(unix)]
pub(crate) fn install(signals: &Signals) -> std::io::Result<()> {
    let mut iter = signal_hook::iterator::Signals::new(SIGNALS)?;
    let signals = signals.clone();
    std::thread::Builder::new()
        .name("bdc-signals".to_owned())
        .spawn(move || {
            for signal in iter.forever() {
                signals.received(signal);
            }
        })
        .map(drop)
}

/// `SIGINT`'s number: Ctrl-C and Ctrl-Break exit 130 as Ctrl-C does (REQ-BDC-0730).
#[cfg(windows)]
const SIGINT: i32 = 2;

/// Ctrl-C and Ctrl-Break stop `cron run` on Windows (exit 130, REQ-BDC-0730):
/// a task on the current runtime that hands each of them to
/// [`Signals::received`]. A handler that cannot be registered is logged at
/// `WARN`: `cron run` then cannot be stopped gracefully that way.
#[cfg(windows)]
pub(crate) fn console_stop(signals: &Signals) -> tokio::task::JoinHandle<()> {
    let signals = signals.clone();
    tokio::spawn(async move {
        let mut c = tokio::signal::windows::ctrl_c()
            .inspect_err(|e| {
                tracing::warn!(error = %e, "cannot handle Ctrl-C; cron run cannot be stopped with it");
            })
            .ok();
        let mut b = tokio::signal::windows::ctrl_break()
            .inspect_err(|e| {
                tracing::warn!(error = %e, "cannot handle Ctrl-Break; cron run cannot be stopped with it");
            })
            .ok();
        // Every Ctrl-C or Ctrl-Break, not only the first: a repeated one during
        // the grace period means "stop now" (`Signals::received`).
        loop {
            let ctrl_c = async {
                match c.as_mut() {
                    Some(c) => {
                        c.recv().await;
                    }
                    None => std::future::pending().await,
                }
            };
            let ctrl_break = async {
                match b.as_mut() {
                    Some(b) => {
                        b.recv().await;
                    }
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = ctrl_c => {}
                () = ctrl_break => {}
            }
            signals.received(SIGINT);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TerminateProcess` on the recorded pid, then the process is gone.
    /// The shared wait in `daemon::stop_recorded_pid` is what the Mac test runs.
    #[cfg(windows)]
    #[test]
    fn terminate_process_stops_the_recorded_pid() -> Result<(), String> {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        let pid = child.id();
        assert!(pid_alive(pid), "the recorded process should be running");
        terminate_pid(pid);
        let started = std::time::Instant::now();
        while pid_alive(pid) && started.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            !pid_alive(pid),
            "TerminateProcess should stop the recorded pid"
        );
        let _ = child.wait().map_err(|error| error.to_string())?;
        Ok(())
    }

    #[test]
    fn the_exit_code_is_128_plus_the_signal() {
        assert_eq!(exit_code(15), 143);
        assert_eq!(exit_code(2), 130);
        assert_eq!(exit_code(1), 129);
        assert_eq!(exit_code(-1), 143);
    }

    /// The first signal is the one recorded, and it sets the stop flag; a
    /// deferred process leaves the bd calls running (cron run's grace).
    /// Planted negative: a second signal does not replace the first.
    #[test]
    fn the_first_signal_is_recorded_and_sets_the_flag() {
        let signals = Signals::new();
        signals.defer_bd_kill();
        assert_eq!(signals.first(), None);
        let kills = std::cell::Cell::new(0);
        signals.received_with(15, || kills.set(kills.get() + 1));
        assert_eq!(signals.first(), Some(15));
        assert!(signals.stop().is_stopped());
        assert_eq!(kills.get(), 0, "deferred: no bd kill yet");
        assert!(!signals.hurry().is_stopped());
        signals.received_with(2, || kills.set(kills.get() + 1));
        assert_eq!(signals.first(), Some(15));
    }

    /// A repeated signal during the grace period is "stop now": the bd calls
    /// are stopped and the hurry flag is set (PE1-RSH-007). Without the
    /// deferral every signal stops the bd calls and none hurries anything.
    #[test]
    fn a_repeated_signal_in_the_grace_period_stops_now() {
        let signals = Signals::new();
        signals.defer_bd_kill();
        let kills = std::cell::Cell::new(0);
        signals.received_with(15, || kills.set(kills.get() + 1));
        assert_eq!((kills.get(), signals.hurry().is_stopped()), (0, false));
        signals.received_with(2, || kills.set(kills.get() + 1));
        assert_eq!((kills.get(), signals.hurry().is_stopped()), (1, true));
        assert_eq!(signals.first(), Some(15), "the exit code stays the first's");

        let plain = Signals::new();
        plain.received_with(15, || kills.set(kills.get() + 1));
        plain.received_with(15, || kills.set(kills.get() + 1));
        assert!(!plain.hurry().is_stopped());
    }
}

/// The real-process test of RSH-001: a `bdc` whose `bd` hangs, with a
/// TERM-ignoring grandchild, gets `SIGTERM`; the grandchild is gone and bdc
/// exits 143 with one envelope on stdout.
///
/// It runs the `bdc` binary from this build, and points it at the
/// `bd-cache-daemon` binary from the same build. `cargo test --workspace`
/// and `cargo test -p bd-cache-cli` both compile those binaries.
#[cfg(all(test, unix))]
mod process_tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        reason = "test code: a failed unwrap is a test failure"
    )]

    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    /// How long the test waits for a pid file or an exit at most.
    const WAIT: Duration = Duration::from_secs(20);

    /// A binary `cargo build` installs at `target/<profile>/<name>`.
    ///
    /// `cargo test` leaves that executable under `deps/` (hyphens become
    /// underscores) beside test harnesses that share the prefix. The harness
    /// `--help` names `--test-threads`; the product binary does not.
    fn profile_bin(name: &str) -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let profile = exe.parent().and_then(Path::parent).unwrap();
        let installed = profile.join(name);
        if installed.is_file() {
            return installed;
        }
        let prefix = format!("{}-", name.replace('-', "_"));
        let deps = profile.join("deps");
        let mut found = std::fs::read_dir(&deps)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|file| file.to_str())
                    .is_some_and(|file| file.starts_with(&prefix) && !file.contains('.'))
                    && !test_harness(path)
            })
            .collect::<Vec<_>>();
        found.sort_by_key(|path| {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
        });
        let Some(path) = found.pop() else {
            panic!(
                "{} is missing, and no {name} executable is in {}",
                installed.display(),
                deps.display()
            );
        };
        path
    }

    /// Whether `path --help` is a Rust test harness, not the product binary.
    fn test_harness(path: &Path) -> bool {
        Command::new(path)
            .arg("--help")
            .output()
            .is_ok_and(|output| {
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                text.contains("--test-threads")
            })
    }

    /// The pid a script wrote whole to `path`, waited for up to [`WAIT`].
    ///
    /// When `bdc` exits first, this stops and reports its stderr. The pid
    /// file is written by the child `bdc` runs, so waiting out the deadline
    /// after that process has gone does not make the file appear.
    fn pid_in(path: &Path, bdc: &mut Child) -> u32 {
        let until = Instant::now() + WAIT;
        loop {
            if let Some(pid) = std::fs::read_to_string(path)
                .ok()
                .and_then(|t| t.strip_suffix('\n').and_then(|t| t.trim().parse().ok()))
            {
                return pid;
            }
            if let Some(status) = bdc.try_wait().unwrap() {
                let mut stderr = String::new();
                let mut stdout = String::new();
                if let Some(mut pipe) = bdc.stderr.take() {
                    let _ = pipe.read_to_string(&mut stderr);
                }
                if let Some(mut pipe) = bdc.stdout.take() {
                    let _ = pipe.read_to_string(&mut stdout);
                }
                panic!(
                    "{} never appeared; bdc exited {status:?}\nstderr: {stderr}\nstdout: {stdout}",
                    path.display()
                );
            }
            assert!(Instant::now() < until, "{} never appeared", path.display());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether `pid` runs: it exists and is not a zombie.
    fn runs(pid: u32) -> bool {
        Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .is_ok_and(|o| {
                let stat = String::from_utf8_lossy(&o.stdout);
                let stat = stat.trim();
                !stat.is_empty() && !stat.starts_with('Z')
            })
    }

    fn kill(signal: &str, pid: u32) {
        let _ = Command::new("kill")
            .args([signal, &pid.to_string()])
            .stderr(Stdio::null())
            .status();
    }

    #[test]
    fn sigterm_kills_the_bd_group_and_exits_143() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let beads = repo.join(".beads");
        std::fs::create_dir_all(&beads).unwrap();
        std::fs::write(
            beads.join("metadata.json"),
            r#"{"dolt_database": "beads", "project_id": "proj-1"}"#,
        )
        .unwrap();
        std::fs::write(beads.join("bd-cache.toml"), "scopes = [\"x\"]\n").unwrap();
        let (bd_pid, grandchild_pid) = (dir.path().join("bd.pid"), dir.path().join("gc.pid"));
        // The fake bd: any call starts a TERM-ignoring grandchild in its group,
        // says its own pid last, then hangs. The script sits beside the test
        // binary. A temp directory can be mounted `noexec`, and then this
        // process execs nothing and the grandchild pid is never written.
        // A child writes the script so this process does not keep a write
        // descriptor a concurrent fork would inherit (Linux ETXTBSY).
        let bd =
            profile_bin("bdc").with_file_name(format!("fake-bd-signal-{}", std::process::id()));
        let _remove_script = RemoveFile(bd.clone());
        let script = format!(
            "#!/bin/sh\n\
             /bin/sh -c 'trap \"\" TERM; echo $$ > \"$1.tmp\"; /bin/mv \"$1.tmp\" \"$1\"; exec /bin/sleep 300' sh '{gc}' &\n\
             while [ ! -f '{gc}' ]; do /bin/sleep 0.01; done\n\
             echo $$ > '{bd}.tmp'; /bin/mv '{bd}.tmp' '{bd}'\n\
             exec /bin/sleep 300\n",
            gc = grandchild_pid.display(),
            bd = bd_pid.display(),
        );
        let wrote = Command::new("/bin/sh")
            .arg("-c")
            .arg("printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"")
            .arg("sh")
            .arg(&script)
            .arg(&bd)
            .status()
            .unwrap();
        assert!(wrote.success(), "the fake bd script was not written");
        let mut bdc = Command::new(profile_bin("bdc"))
            .args([
                "--repo",
                repo.to_str().unwrap(),
                "--bd",
                bd.to_str().unwrap(),
            ])
            .args(["cache", "refresh", "scopes", "x"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", std::env::temp_dir())
            .env("BD_CACHE_DAEMON", profile_bin("bd-cache-daemon"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Ready: the bd and its grandchild run, so bdc is inside a bounded call.
        let grandchild = pid_in(&grandchild_pid, &mut bdc);
        let bd_leader = pid_in(&bd_pid, &mut bdc);
        kill("-TERM", bdc.id());
        let until = Instant::now() + WAIT;
        let status = loop {
            if let Some(status) = bdc.try_wait().unwrap() {
                break Some(status);
            }
            if Instant::now() >= until {
                break None;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let grandchild_ran = runs(grandchild);
        for pid in [grandchild, bd_leader] {
            if runs(pid) {
                kill("-KILL", pid);
            }
        }
        let Some(status) = status else {
            let _ = bdc.kill();
            panic!("bdc did not exit after SIGTERM");
        };
        let out = bdc.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            status.code(),
            Some(143),
            "{status:?}, stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!grandchild_ran, "the grandchild {grandchild} survived bdc");
        assert!(!runs(bd_leader), "the bd {bd_leader} survived bdc");
        let envelope: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert!(envelope.get("ok").is_some(), "{stdout}");
    }

    /// Removes a script planted beside the test binary.
    struct RemoveFile(PathBuf);

    impl Drop for RemoveFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}
