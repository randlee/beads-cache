//! A Windows job object around one child and every process that child starts.
//!
//! The child is created suspended, assigned to the job, then resumed, so a
//! grandchild is in the job before it runs. [`ProcessTree::kill`] terminates
//! the job. While the tree is held, closing the job (including when this
//! process is killed outright) also terminates it
//! (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`). [`ProcessTree::release`] clears
//! that so a normal exit can leave a process behind, as a Unix process group
//! does.

use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command};
use std::ptr;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    OpenThread, ResumeThread, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_SUSPENDED,
    THREAD_SUSPEND_RESUME,
};

/// The job a supervised child and its descendants run in.
#[derive(Debug)]
pub struct ProcessTree {
    job: Job,
}

impl ProcessTree {
    /// Spawns `command` inside a new job.
    ///
    /// Creation flags already on `command` are replaced: the child is
    /// suspended, in its own process group, and has no console window.
    ///
    /// # Errors
    ///
    /// The process could not be started, the job could not be created or
    /// assigned, or the suspended child could not be resumed. A child that
    /// was started is killed before the error is returned.
    pub fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
        command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        let job = match Job::new().and_then(|job| job.assign(&child).map(|()| job)) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        if let Err(error) = resume(&child) {
            let _ = job.terminate();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, Self { job }))
    }

    /// Terminates every process in the job.
    pub fn kill(&self) {
        let _ = self.job.terminate();
    }

    /// Stops the job from killing whatever is left when this value is dropped.
    pub fn release(&self) {
        let _ = self.job.kill_on_close(false);
    }
}

/// An unnamed job object, closed on drop.
#[derive(Debug)]
struct Job(OwnedHandle);

impl Job {
    /// A new job that kills its processes when it is closed.
    fn new() -> io::Result<Self> {
        // SAFETY: both arguments may be null (default security, no name); the call
        // reads nothing else.
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid handle that nothing else owns: it was just created.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
        job.kill_on_close(true)?;
        Ok(job)
    }

    /// Sets or clears `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
    fn kill_on_close(&self, on: bool) -> io::Result<()> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        if on {
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        let len = size_u32::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()?;
        // SAFETY: the job handle is live (owned by `self`); `info` is a
        // JOBOBJECT_EXTENDED_LIMIT_INFORMATION of `len` bytes, only read during the call.
        check(unsafe {
            SetInformationJobObject(
                self.raw(),
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                len,
            )
        })
    }

    /// Puts `child` in the job.
    fn assign(&self, child: &Child) -> io::Result<()> {
        // SAFETY: both handles are live for the call: the job's is owned by `self`,
        // the process's by `child` (with the full access `CreateProcess` grants).
        check(unsafe { AssignProcessToJobObject(self.raw(), child.as_raw_handle()) })
    }

    /// Terminates every process in the job.
    fn terminate(&self) -> io::Result<()> {
        // SAFETY: the job handle is live (owned by `self`); no pointers are passed.
        check(unsafe { TerminateJobObject(self.raw(), 1) })
    }

    fn raw(&self) -> HANDLE {
        self.0.as_raw_handle()
    }
}

/// Resumes the threads of `child`, which was created suspended.
fn resume(child: &Child) -> io::Result<()> {
    let pid = child.id();
    // SAFETY: no pointers are passed; the result is checked below.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a valid snapshot handle that nothing else owns.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = THREADENTRY32 {
        dwSize: size_u32::<THREADENTRY32>()?,
        ..THREADENTRY32::default()
    };
    let mut resumed = false;
    // SAFETY: the snapshot handle is live; `entry` is a writable THREADENTRY32
    // with `dwSize` set, as the call requires.
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == pid {
            // SAFETY: no pointers are passed; the result is checked below.
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if thread.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: `thread` is a valid handle that nothing else owns.
            let thread = unsafe { OwnedHandle::from_raw_handle(thread) };
            // SAFETY: the thread handle is live and has THREAD_SUSPEND_RESUME access.
            if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                return Err(io::Error::last_os_error());
            }
            resumed = true;
        }
        // SAFETY: as for `Thread32First`.
        more = unsafe { Thread32Next(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    }
    if resumed {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "no thread of the suspended child {pid} was found"
        )))
    }
}

/// A Win32 `BOOL` result as an `io::Result`.
fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The size of `T` as the `u32` a Win32 length argument takes.
fn size_u32<T>() -> io::Result<u32> {
    u32::try_from(std::mem::size_of::<T>()).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::ProcessTree;

    #[test]
    fn a_job_kill_stops_the_child() -> Result<(), String> {
        let mut command = Command::new("ping");
        command
            .args(["-n", "60", "127.0.0.1"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let (mut child, tree) =
            ProcessTree::spawn(&mut command).map_err(|error| error.to_string())?;
        tree.kill();
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    assert!(
                        !status.success(),
                        "the job kill should stop ping before it finishes"
                    );
                    return Ok(());
                }
                Ok(None) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => return Err("ping was still running after the job kill".to_owned()),
                Err(error) => return Err(error.to_string()),
            }
        }
    }
}
