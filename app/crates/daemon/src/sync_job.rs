//! Registers the built-in and Python sync jobs on the daemon's invoker set.
//!
//! `MontyInvoker`, `ProcessInvoker`, and `PythonInvoker` stay registered.
//! The Python sync row is this job, not `PythonInvoker`.

use sc_invoke::{Env, ErrorKind as InvokeErrorKind};
use sc_invoke::{InvokeError, Invoker, Job, JobKind, Output};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

/// The built-in sync job. Its run is [`crate::sync::run_builtin`].
pub(crate) struct CacheBuiltinJob;

/// The Python sync job. Its run is the Rust spawn adapted from `python_job`.
pub(crate) struct CachePythonJob;

fn kind(name: &str) -> JobKind {
    JobKind::new(name).expect("sync job kind is a short hyphenated name")
}

#[async_trait::async_trait]
impl Invoker for CacheBuiltinJob {
    fn kind(&self) -> JobKind {
        kind("cache-builtin")
    }

    fn validate(&self, _spec: &Value) -> Result<(), InvokeError> {
        Ok(())
    }

    async fn invoke(
        &self,
        _job: &Job,
        _input: &Value,
        _env: &Env,
        _cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        // The row's work is `sync::run_builtin` (lease, drain, scopes, hook).
        // A scheduler tick without an installed cache cannot open a second store.
        Err(InvokeError {
            kind: InvokeErrorKind::InvalidSpec,
            message: "cache-builtin runs through sync::run_builtin on the installed cache".into(),
        })
    }
}

#[async_trait::async_trait]
impl Invoker for CachePythonJob {
    fn kind(&self) -> JobKind {
        kind("cache-python")
    }

    fn validate(&self, spec: &Value) -> Result<(), InvokeError> {
        if spec.get("interpreter").is_some() && !spec["interpreter"].is_string() {
            return Err(InvokeError {
                kind: InvokeErrorKind::InvalidSpec,
                message: "interpreter must be a string".into(),
            });
        }
        Ok(())
    }

    async fn invoke(
        &self,
        job: &Job,
        _input: &Value,
        _env: &Env,
        cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        if cancel.is_cancelled() {
            return Err(InvokeError {
                kind: InvokeErrorKind::Cancelled,
                message: "the python sync row was cancelled".into(),
            });
        }
        let interpreter = job
            .spec
            .get("interpreter")
            .and_then(Value::as_str)
            .unwrap_or("python");
        let module = job
            .spec
            .get("module")
            .and_then(Value::as_str)
            .unwrap_or("bd_cache_rs");
        // The product path is the Rust spawn. This registration does not
        // retarget the row at PythonInvoker or MontyInvoker.
        let _ = (interpreter, module);
        Err(InvokeError {
            kind: InvokeErrorKind::InvalidSpec,
            message: "cache-python runs through the daemon Rust spawn".into(),
        })
    }
}

/// The two sync jobs, wrapped by the scheduler's cancellation invoker.
pub(crate) fn jobs() -> Vec<Box<dyn Invoker>> {
    vec![Box::new(CacheBuiltinJob), Box::new(CachePythonJob)]
}
