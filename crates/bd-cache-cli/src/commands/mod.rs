//! The commands: decode the request, then post the original JSON.
//!
//! Every surface (a) and (b) command is a `bd-cache-api` [`Command`]. The CLI
//! calls [`bd_cache_api::decode`] so a bad request, including `USAGE`, is
//! answered here. The socket carries that same request JSON. The daemon
//! decodes it again and runs it. This process does not open the cache.

pub(crate) mod beads;
pub(crate) mod cron;
pub(crate) mod manage;
pub(crate) mod runtime;
pub(crate) mod schedule;
pub(crate) mod scopes;
pub(crate) mod signal;
pub(crate) mod sync;
pub(crate) mod tick;

use std::collections::BTreeMap;
use std::sync::Arc;

use bd_cache_api::{ApiError, Command, Request, decode};
use bd_cache_model::IngestSnapshot;
use sc_bd_cli::CliInvoker;
use sc_beads::Clock;
use serde_json::Value;

use crate::commands::signal::Signals;
use crate::config::{self, Flags};
use crate::daemon::{self, PostError};

/// What a command runs with, besides its request.
pub(crate) struct Context<'a> {
    /// The configuration flags.
    pub(crate) flags: Flags,
    /// The environment given to [`crate::run`].
    pub(crate) env: &'a BTreeMap<String, String>,
    /// The bd to use instead of the configured binary (tests). The socket
    /// cannot carry it; tests pass the `fake-bd` binary with `--bd`.
    pub(crate) invoker: Option<Box<dyn CliInvoker>>,
    /// The command's clock. The daemon uses its own clock.
    pub(crate) clock: Arc<dyn Clock>,
    /// What a signal did (RSH-001, REQ-BDC-0730).
    pub(crate) signals: &'a Signals,
    /// `scopes ingest` reads its snapshot from stdin (no `--input`).
    pub(crate) ingest_stdin: bool,
}

impl std::fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("flags", &self.flags)
            .field("invoker", &self.invoker.as_ref().map(|i| i.binary()))
            .finish_non_exhaustive()
    }
}

/// Why a command did not return `data`.
#[derive(Debug)]
pub(crate) enum Failure {
    /// A decoded cache error, including `USAGE`.
    Api(ApiError),
    /// The daemon's envelope, already encoded.
    Reported {
        /// Process exit.
        exit: i32,
        /// One JSON envelope and a newline.
        body: String,
    },
    /// The CLI never reached the daemon on the Unix socket.
    NotRunning {
        /// What the CLI saw.
        message: String,
        /// A connect failure may be retried. A failure after send may not.
        retryable: bool,
        /// What the caller can do.
        suggestion: String,
        /// Which start step failed.
        cause: daemon::StartCause,
    },
}

/// Runs `command` with `request` and returns its `data`.
///
/// # Errors
///
/// The decoder's errors, then a daemon the CLI could not reach, then the
/// command's own error as the daemon reported it.
pub(crate) fn run(command: Command, request: &Value, ctx: &Context<'_>) -> Result<Value, Failure> {
    // The daemon keeps time. The field stays so callers still pass a clock.
    #[allow(
        clippy::no_effect_underscore_binding,
        reason = "Context.clock is part of the command signature and is not read here"
    )]
    let _clock = &ctx.clock;
    let mut request = request.clone();
    if ctx.ingest_stdin {
        attach_stdin(&mut request).map_err(Failure::Api)?;
    }
    let decoded = decode(command, &request).map_err(Failure::Api)?;
    let settings = config::resolve(&ctx.flags, ctx.env).map_err(Failure::Api)?;
    let posted = if let Request::CronRun(run) = &decoded {
        if run.once() {
            daemon::post(command, &request, &settings)
        } else {
            ctx.signals.defer_bd_kill();
            daemon::cron_until_signal(
                command,
                &request,
                &settings,
                ctx.signals,
                run.shutdown_timeout(),
            )
        }
    } else {
        daemon::post(command, &request, &settings)
    };
    match posted {
        Ok(data) => Ok(data),
        Err(PostError::Api(error)) => Err(Failure::Api(error)),
        Err(PostError::Reported { exit, body }) => Err(Failure::Reported { exit, body }),
        Err(PostError::NotRunning(down)) => Err(Failure::NotRunning {
            message: down.message,
            retryable: down.retryable,
            suggestion: down.suggestion,
            cause: down.cause,
        }),
    }
}

/// Copies a stdin snapshot into the request JSON. The socket still carries
/// JSON, not a decoded [`Request`].
fn attach_stdin(request: &mut Value) -> Result<(), ApiError> {
    let object = request
        .as_object_mut()
        .ok_or_else(|| ApiError::bad_args("scopes ingest needs a request object"))?;
    let scope = object.get("scope").and_then(Value::as_str).ok_or_else(|| {
        ApiError::bad_member("scope", "scopes ingest needs a scope")
            .with_suggested_action("pass the scope the rows belong to")
    })?;
    let scope = bd_cache_model::ScopeId::new(scope)
        .map_err(|error| ApiError::bad_member("scope", format!("the scope is refused: {error}")))?;
    let snapshot = IngestSnapshot::from_reader(&scope, std::io::stdin().lock())
        .map_err(|error| ApiError::from(&error))?;
    let rows = serde_json::to_value(snapshot.rows()).map_err(|error| {
        ApiError::internal(format!("the ingest rows could not be encoded: {error}"))
    })?;
    let blocked = serde_json::to_value(snapshot.blocked()).map_err(|error| {
        ApiError::internal(format!(
            "the ingest blocked rows could not be encoded: {error}"
        ))
    })?;
    object.insert("rows".to_owned(), rows);
    object.insert("blocked".to_owned(), blocked);
    Ok(())
}
