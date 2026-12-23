//! Minimal async CLI transport prototype. Only guarded close is implemented.
use async_trait::async_trait;
use sc_beads::{
    backend_async::{
        Applied, Backend, BackendError, Page, PageCursor, PageQuery, Write, WriteView,
    },
    v0, BeadId, Clock, Deadline, ProjectRef,
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::io::AsyncReadExt;

/// Captured process output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Process exit status.
    pub status: i32,
    /// Standard output.
    pub stdout: Vec<u8>,
    /// Standard error.
    pub stderr: Vec<u8>,
}
/// Process invocation failure.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The process failed to start or its pipes failed.
    #[error("process error: {0}")]
    Spawn(#[from] std::io::Error),
    /// Deadline elapsed.
    #[error("deadline expired")]
    Deadline,
    /// Captured output exceeded the limit.
    #[error("output over {0} bytes")]
    OutputCap(usize),
}
/// Injected bounded process boundary.
#[async_trait]
pub trait Runner: Send + Sync {
    /// Runs bd in the given workspace under the supplied deadline.
    async fn run(&self, cwd: &Path, argv: &[OsString], d: Deadline) -> Result<Output, RunError>;
}
/// Tokio process adapter.
pub struct TokioRunner {
    /// bd executable.
    pub bd: PathBuf,
    /// Per-stream output limit.
    pub output_cap: usize,
    clock: Arc<dyn Clock>,
}
#[async_trait]
impl Runner for TokioRunner {
    async fn run(&self, cwd: &Path, argv: &[OsString], d: Deadline) -> Result<Output, RunError> {
        if d.expired(self.clock.as_ref()) {
            return Err(RunError::Deadline);
        }
        let duration = d.remaining(self.clock.as_ref());
        let mut child = tokio::process::Command::new(&self.bd)
            .current_dir(cwd)
            .args(argv)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("stdout unavailable"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| std::io::Error::other("stderr unavailable"))?;
        let cap = self.output_cap;
        tokio::time::timeout(duration, async move {
            let (out, err, status) = tokio::try_join!(
                read_bounded(stdout, cap),
                read_bounded(stderr, cap),
                async { child.wait().await.map_err(RunError::Spawn) },
            )?;
            Ok(Output {
                status: status.code().unwrap_or(-1),
                stdout: out,
                stderr: err,
            })
        })
        .await
        .map_err(|_elapsed| RunError::Deadline)?
    }
}

async fn read_bounded<R: tokio::io::AsyncRead + Unpin>(
    pipe: R,
    cap: usize,
) -> Result<Vec<u8>, RunError> {
    let mut bytes = Vec::new();
    pipe.take(u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() > cap {
        return Err(RunError::OutputCap(cap));
    }
    Ok(bytes)
}

/// CLI backend over an injectable async runner.
pub struct CliBackend {
    cwd: PathBuf,
    clock: Arc<dyn Clock>,
    runner: Arc<dyn Runner>,
}
impl CliBackend {
    /// Creates a backend using a bounded Tokio runner.
    pub fn new(bd: PathBuf, cwd: PathBuf, clock: Arc<dyn Clock>) -> Self {
        let runner = Arc::new(TokioRunner {
            bd,
            output_cap: 64 * 1024 * 1024,
            clock: Arc::clone(&clock),
        });
        Self { cwd, clock, runner }
    }
    /// Replaces the runner, for deterministic tests.
    #[must_use]
    pub fn with_runner(mut self, runner: Arc<dyn Runner>) -> Self {
        self.runner = runner;
        self
    }
    async fn call(&self, args: &[OsString], d: Deadline) -> Result<Output, BackendError> {
        if d.expired(self.clock.as_ref()) {
            return Err(BackendError::Unavailable("deadline expired".into()));
        }
        self.runner
            .run(&self.cwd, args, d)
            .await
            .map_err(|e| BackendError::Unavailable(e.to_string()))
    }
}
#[async_trait]
impl Backend for CliBackend {
    async fn context(
        &self,
        _p: &ProjectRef,
        _d: Deadline,
    ) -> Result<v0::ContextResponse, BackendError> {
        Err(BackendError::Unavailable(
            "prototype: context not implemented".into(),
        ))
    }
    async fn list_page(
        &self,
        _p: &ProjectRef,
        _q: &PageQuery,
        _c: Option<&PageCursor>,
        _d: Deadline,
    ) -> Result<Page, BackendError> {
        Err(BackendError::Unavailable(
            "prototype: list not implemented".into(),
        ))
    }
    async fn get_many(
        &self,
        _p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::IssueDetails>, BackendError> {
        let mut args = vec![OsString::from("show")];
        args.extend(ids.iter().map(|id| OsString::from(id.as_str())));
        args.push("--json".into());
        let output = self.call(&args, d).await?;
        if output.status != 0 {
            return Err(BackendError::Unavailable("bd show failed".into()));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|e| BackendError::Unavailable(format!("bd show JSON: {e}")))
    }
    async fn dependencies(
        &self,
        _p: &ProjectRef,
        _ids: &[BeadId],
        _d: Deadline,
    ) -> Result<Vec<v0::Dependency>, BackendError> {
        Err(BackendError::Unavailable(
            "prototype: dependencies not implemented".into(),
        ))
    }
    async fn apply(&self, p: &ProjectRef, w: &Write, d: Deadline) -> Result<Applied, BackendError> {
        let WriteView::Close { id, expected, .. } = w.view() else {
            return Err(BackendError::Unavailable(
                "prototype: write variant not implemented".into(),
            ));
        };
        let args = [
            "close".into(),
            id.as_str().into(),
            "--if-revision".into(),
            expected.0.as_str().into(),
            "--json".into(),
        ];
        let output = self.call(&args, d).await?;
        if output.status == 13 {
            let theirs = self
                .get_many(p, std::slice::from_ref(id), d)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| {
                    BackendError::Unavailable(
                        "bd show returned no issue after precondition failure".into(),
                    )
                })?;
            return Err(BackendError::Precondition {
                id: id.clone(),
                theirs: Box::new(theirs),
            });
        }
        Err(BackendError::Unavailable(
            "prototype: successful and refused writes not implemented".into(),
        ))
    }
}

impl std::fmt::Debug for TokioRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokioRunner")
            .field("bd", &self.bd)
            .field("output_cap", &self.output_cap)
            .finish_non_exhaustive()
    }
}
impl std::fmt::Debug for CliBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliBackend")
            .field("cwd", &self.cwd)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_beads::{testing::ManualClock, Revision};
    use std::time::Duration;

    struct FakeBd;
    #[async_trait]
    impl Runner for FakeBd {
        async fn run(
            &self,
            _cwd: &Path,
            argv: &[OsString],
            _d: Deadline,
        ) -> Result<Output, RunError> {
            let args: Vec<_> = argv
                .iter()
                .map(|v| v.to_string_lossy().into_owned())
                .collect();
            let (status, stdout) = if args == ["close", "bc-a1", "--if-revision", "6", "--json"] {
                (13, Vec::new())
            } else if args == ["show", "bc-a1", "--json"] {
                (0, serde_json::to_vec(&serde_json::json!([{ "id":"bc-a1", "title":"a", "priority":2, "created_at":"2026-01-01T00:00:00Z", "updated_at":"2026-01-01T00:00:00Z", "revision":"7" }])).expect("fixture JSON"))
            } else {
                panic!("unexpected argv: {args:?}")
            };
            Ok(Output {
                status,
                stdout,
                stderr: Vec::new(),
            })
        }
    }
    #[tokio::test]
    async fn stale_revision_exit_13_becomes_precondition_with_theirs() {
        let clock = Arc::new(ManualClock::default());
        let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(30));
        let backend =
            CliBackend::new("bd".into(), "/w".into(), clock).with_runner(Arc::new(FakeBd));
        let body = serde_json::from_value(serde_json::json!({"actor":"me"})).expect("close body");
        let write = Write::close(
            BeadId::new("bc-a1").expect("id"),
            body,
            Revision("6".into()),
        )
        .expect("guard");
        let result = backend
            .apply(&ProjectRef::local(None), &write, deadline)
            .await;
        match result {
            Err(BackendError::Precondition { id, theirs }) => {
                assert_eq!(id.as_str(), "bc-a1");
                assert_eq!(theirs.revision, "7");
            }
            other => panic!("expected precondition: {other:?}"),
        }
    }
}
