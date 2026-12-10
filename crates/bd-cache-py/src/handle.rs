//! `bd_cache_rs.Cache`: the Python handle over the daemon's Unix socket.
//!
//! Threading follows ADR-CORE-0001 and ADR-PY-0003: verbs run one at a time
//! behind the slot mutex. A verb that panics closes the handle. The handle
//! does not open the cache file.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use bd_cache_api::{Command, decode};
use bd_cache_model::{CacheError as ModelError, IdemKey, OPS, ScopeId};
use pyo3::exceptions::{PyBaseException, PyOSError, PyValueError};
use pyo3::prelude::*;
use sc_bd_cli::argv::ALL_STATUSES;
use sc_beads::{Actor, BeadId};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::compose::{self, OpenError, OpenKind, Opened, Overrides};
use crate::convert::to_py;
use crate::convert::{json_text, positive_seconds, reply, seconds};
use crate::error::{ClosedError, api_err, bad_argument, cache_err};
use crate::slot::{NotRun, Slot};

/// The cache of one repository, served by the daemon over a Unix socket.
///
/// Open it with the repository root. `.beads/bd-cache.toml` supplies the
/// settings; the keyword arguments override the file's keys. Opening starts no
/// `bd` process. One process holds one connection per cache file, so a second
/// open of the same file in the same process raises `CacheError`
/// (`BD_CACHE.STORE_IN_USE`) until the first is closed.
///
/// Every verb returns plain Python objects (`dict`, `list`, `str`, `int`,
/// `bool`, `None`) and raises `CacheError` for a typed cache error or
/// `ValueError` for an argument that is not valid (a bead id with whitespace, a
/// negative timeout, a malformed phase name).
#[pyclass(name = "Cache", module = "bd_cache_rs")]
#[derive(Debug)]
pub(crate) struct PyCache {
    // A `Slot` (mutex + closed flag): `Cache` is `!Sync` (ADR-CORE-0001), a
    // pyclass must be `Sync`, and verbs must not interleave on the one store
    // connection. After a panicking verb the slot drops the connection and
    // closes (ADR-PY-0003); it never keeps a half-used connection.
    inner: Slot<Inner>,
    path: PathBuf,
}

pub(crate) struct Inner {
    /// The daemon socket and the process-local claim.
    opened: Opened,
}

impl Inner {
    /// The one place the opened parts become the slot's value.
    fn from_opened(opened: Opened) -> (Self, PathBuf) {
        let path = opened.cache_path.clone();
        (Self { opened }, path)
    }

    /// Posts `request` and returns the envelope's `data`.
    pub(crate) fn post(
        &self,
        command: Command,
        request: &Value,
    ) -> Result<Value, bd_cache_api::ApiError> {
        self.opened.post(command, request)
    }

    fn post_with(
        &self,
        command: Command,
        request: &Value,
        settings: &Value,
    ) -> Result<Value, bd_cache_api::ApiError> {
        self.opened.post_with(command, request, settings)
    }

    pub(crate) fn socket(&self) -> &std::path::Path {
        self.opened.socket()
    }
}

impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inner").finish_non_exhaustive()
    }
}

/// The `bd_cache_rs` module's version: the wheel's, which versions the reply shapes.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The phase-a scope a 0.1 verb's `phase` names: `x` or the legacy-prefixed
/// `x` (REQ-BDC-0812 as amended, ADR-BDC-0013), the prefix rule applied here
/// once; `ValueError` for a name that is not a scope name. The verbs then
/// refuse, inside the call, a registered filter scope of that name
/// ([`bd_cache::Cache::legacy_scope`], which strips nothing again).
fn scope(phase: &str) -> PyResult<ScopeId> {
    compose::parse_phase(phase).map_err(|e| PyValueError::new_err(format!("phase: {e}")))
}

/// Settings that tell the daemon this post is a 0.1 verb.
fn v01() -> Value {
    json!({"compat": "0.1"})
}

/// `v01` plus `extra` keys. `extra` wins on a shared key.
fn v01_with(extra: Value) -> Value {
    let mut settings = v01();
    if let (Some(base), Some(extra)) = (settings.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
    settings
}

/// A 0.1 `get(miss_timeout=0)` reports `BD_UNAVAILABLE`. The 0.2 verb keeps
/// `NOT_CACHED`.
fn zero_miss(error: bd_cache_api::ApiError) -> bd_cache_api::ApiError {
    if error.code() != "BD_CACHE.NOT_CACHED" {
        return error;
    }
    bd_cache_api::ApiError::from_envelope(
        Some("unavailable"),
        "BD_CACHE.BD_UNAVAILABLE",
        error.message(),
        Map::new(),
        Some(
            "transient backend outage: the drain retries without counting an attempt; a timed-out write retries"
                .to_owned(),
        ),
    )
}

/// `resolve` of a seq that is not escalated, including one that is absent,
/// is `NOT_ESCALATED` on the 0.1 verb.
fn not_escalated(error: bd_cache_api::ApiError) -> bd_cache_api::ApiError {
    if error.code() != "BD_CACHE.NOT_FOUND" {
        return error;
    }
    bd_cache_api::ApiError::from_envelope(
        Some("conflict"),
        "BD_CACHE.NOT_ESCALATED",
        error.message(),
        error.details().clone(),
        Some("resolve only entries listed as escalated in status".to_owned()),
    )
}

/// A number of attempts from 1 to `MAX_MAX_ATTEMPTS`.
fn attempts(n: i64) -> PyResult<u32> {
    u32::try_from(n)
        .ok()
        .filter(|n| (1..=bd_cache_model::MAX_MAX_ATTEMPTS).contains(n))
        .ok_or_else(|| {
            bad_argument(
                "max_attempts",
                format!(
                    "{n} is not a whole number of attempts from 1 to {}",
                    bd_cache_model::MAX_MAX_ATTEMPTS
                ),
            )
        })
}

fn bead_id(bead: &str) -> PyResult<BeadId> {
    BeadId::new(bead).map_err(|e| bad_argument("bead", e))
}

fn parse_actor(actor: &str) -> PyResult<Actor> {
    Actor::new(actor).map_err(|e| bad_argument("actor", e))
}

#[pymethods]
impl PyCache {
    /// Opens the cache of the repository at `repo_root`.
    ///
    /// `bd_binary` is the `bd` program (default `bd`), run in `project_dir`
    /// (default `repo_root`). `scopes`, `cache_path`, `call_timeout_s`,
    /// `miss_fill_timeout_ms` and `max_attempts` override the same keys of
    /// `.beads/bd-cache.toml`.
    #[new]
    #[pyo3(signature = (
        repo_root,
        *,
        bd_binary = "bd",
        project_dir = None,
        scopes = None,
        cache_path = None,
        call_timeout_s = None,
        miss_fill_timeout_ms = None,
        max_attempts = None,
    ))]
    #[expect(
        clippy::too_many_arguments,
        clippy::needless_pass_by_value,
        reason = "the keyword arguments mirror the config keys; PyO3 extracts owned values"
    )]
    fn new(
        py: Python<'_>,
        repo_root: PathBuf,
        bd_binary: &str,
        project_dir: Option<PathBuf>,
        scopes: Option<Vec<String>>,
        cache_path: Option<PathBuf>,
        call_timeout_s: Option<f64>,
        miss_fill_timeout_ms: Option<f64>,
        max_attempts: Option<i64>,
    ) -> PyResult<Self> {
        let scopes = scopes
            .map(|names| {
                names
                    .iter()
                    .map(|n| {
                        compose::parse_phase(n).map_err(|_error| {
                            PyValueError::new_err(format!("scopes: {n:?} is not a phase name"))
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        let overrides = Overrides {
            cache_path,
            scopes,
            call_timeout: call_timeout_s
                .map(|t| {
                    positive_seconds(
                        "call_timeout_s",
                        t,
                        Duration::from_secs(bd_cache_model::MAX_CALL_TIMEOUT_S),
                    )
                })
                .transpose()?,
            miss_fill_timeout: miss_fill_timeout_ms
                .map(|ms| {
                    positive_seconds(
                        "miss_fill_timeout_ms",
                        ms / 1000.0,
                        Duration::from_millis(bd_cache_model::MAX_MISS_FILL_TIMEOUT_MS),
                    )
                })
                .transpose()?,
            max_attempts: max_attempts.map(attempts).transpose()?,
        };
        let opened = py
            .detach(|| compose::open(&repo_root, bd_binary, project_dir.as_deref(), overrides))
            .map_err(|e| open_err(py, e))?;
        let (inner, path) = Inner::from_opened(opened);
        Ok(Self {
            path,
            inner: Slot::new(inner),
        })
    }

    /// The cache file.
    #[getter]
    fn path(&self) -> PathBuf {
        self.path.clone()
    }

    /// True once `close()` has run, or a verb that panicked closed the handle.
    ///
    /// True as soon as `close()` begins, even while a verb on another thread is
    /// still finishing.
    #[getter]
    fn closed(&self) -> bool {
        self.inner.is_closed()
    }

    /// Closes the store connection; every later verb raises `ClosedError`.
    ///
    /// The verb in flight on another thread finishes first; the connection is
    /// dropped here with the GIL released.
    fn close(&self, py: Python<'_>) {
        py.detach(|| self.inner.close());
    }

    fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    #[pyo3(signature = (*_args))]
    fn __exit__(&self, py: Python<'_>, _args: &Bound<'_, pyo3::types::PyTuple>) -> bool {
        self.close(py);
        false
    }

    /// The bead's cached row with pending writes replayed (REQ-BDC-0907).
    ///
    /// On a miss, one bounded `bd list --id` runs: `miss_timeout` seconds, else the
    /// configured miss-fill timeout. Returns `{row: {bead, stale, blocked},
    /// scope_last_ok_at, pending, outage}`.
    #[pyo3(signature = (bead, miss_timeout = None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        bead: &str,
        miss_timeout: Option<f64>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let id = bead_id(bead)?;
        let timeout = miss_timeout
            .map(|t| seconds("miss_timeout", t))
            .transpose()?;
        let mut request = json!({ "id": id.as_str() });
        if let Some(timeout) = timeout {
            request["miss_timeout_ms"] = json!(crate::view::millis(timeout));
        }
        let zero = timeout.is_some_and(|timeout| timeout.is_zero());
        match self.legacy_data(py, Command::IssuesGet, request) {
            Ok(data) => to_py(py, &crate::view::issues_get(&data)),
            Err(Exchange::Api(error)) if zero => Err(api_err(py, &zero_miss(error))),
            Err(error) => Err(exchange_err(py, error)),
        }
    }

    /// A fresh read of `ids` (one `bd list --id`, all statuses) under `timeout` seconds.
    ///
    /// The rows are stored with force and returned with pending writes replayed, as
    /// a list of `{bead, stale, blocked}` (REQ-BDC-0907).
    #[expect(clippy::needless_pass_by_value, reason = "PyO3 extracts an owned list")]
    fn refresh<'py>(
        &self,
        py: Python<'py>,
        ids: Vec<String>,
        timeout: f64,
    ) -> PyResult<Bound<'py, PyAny>> {
        let ids = ids
            .iter()
            .map(|i| bead_id(i))
            .collect::<PyResult<Vec<_>>>()?;
        let timeout = seconds("timeout", timeout)?;
        self.remote_view(
            py,
            Command::CacheRefreshIssues,
            json!({
                "ids": ids.iter().map(|id| id.as_str()).collect::<Vec<_>>(),
                "timeout_ms": crate::view::millis(timeout),
            }),
            v01(),
            crate::view::refresh_issues,
        )
    }

    /// Journals one write after validating it and checking its precondition.
    ///
    /// `op` is `close`, `update` or `dep_add`. `args` and `precondition` are a
    /// JSON `str` or any object `json.dumps` accepts (`precondition` may be
    /// `None`). Returns `{seq, duplicate}`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the verb's arguments are the BD-CACHE write fields"
    )]
    fn write<'py>(
        &self,
        py: Python<'py>,
        bead: &str,
        op: &str,
        args: &Bound<'py, PyAny>,
        precondition: Option<&Bound<'py, PyAny>>,
        idem_key: &str,
        actor: &str,
    ) -> PyResult<Bound<'py, PyAny>> {
        let id = bead_id(bead)?;
        if !OPS.contains(&op) {
            return Err(bad_argument(
                "op",
                format!("{op:?} is not an op; use one of {}", OPS.join(", ")),
            ));
        }
        let key = IdemKey::new(idem_key).map_err(|e| bad_argument("idem_key", e))?;
        let who = parse_actor(actor)?;
        let args_json = json_text(py, args)?;
        let pre_json = match precondition {
            Some(p) if !p.is_none() => json_text(py, p)?,
            _ => String::new(),
        };
        if let Err(error) = bd_cache_model::parse_precondition(&pre_json) {
            return Err(cache_err(py, &error));
        }
        let args_value: Value = serde_json::from_str(&args_json).map_err(|error| {
            cache_err(
                py,
                &ModelError::BadArgs {
                    detail: format!("args are not JSON: {error}"),
                },
            )
        })?;
        if op == "update"
            && crate::view::write_body(op, id.as_str(), "", "", &args_value, &Value::Null)
                .get("patch")
                .and_then(Value::as_object)
                .is_some_and(Map::is_empty)
        {
            return Err(cache_err(
                py,
                &ModelError::BadArgs {
                    detail: "update needs one of status, assignee, add_labels, remove_labels, append_notes, metadata".to_owned(),
                },
            ));
        }
        let pre_value = if pre_json.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&pre_json).unwrap_or(Value::Null)
        };
        let command = match op {
            "close" => Command::IssuesClose,
            "dep_add" => Command::DependenciesAdd,
            _ => Command::IssuesUpdate,
        };
        self.remote_view(
            py,
            command,
            crate::view::write_body(
                op,
                id.as_str(),
                who.as_str(),
                key.as_str(),
                &args_value,
                &pre_value,
            ),
            v01(),
            crate::view::write_receipt,
        )
    }

    /// The cached rows of a known phase, newest overlay applied.
    ///
    /// Returns `{scope, last_ok_at, rows, outage}`; `status` and `label` filter the rows.
    #[pyo3(signature = (phase, status = None, label = None))]
    fn list<'py>(
        &self,
        py: Python<'py>,
        phase: &str,
        status: Option<String>,
        label: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let s = scope(phase)?;
        if let Some(st) = status
            .as_deref()
            .filter(|st| !ALL_STATUSES.split(',').any(|known| known == *st))
        {
            return Err(bad_argument(
                "status",
                format!("{st:?} is not a bd status; use one of {ALL_STATUSES}"),
            ));
        }
        let mut request = Map::new();
        request.insert("scope".to_owned(), json!(s.to_string()));
        if let Some(status) = status {
            request.insert("status".to_owned(), json!([status]));
        }
        if let Some(label) = label {
            request.insert("label".to_owned(), json!([label]));
        }
        self.remote_view(
            py,
            Command::IssuesList,
            Value::Object(request),
            v01(),
            crate::view::issues_list,
        )
    }

    /// The phase's ready beads (REQ-BDC-0911, REQ-BDC-0912).
    ///
    /// With `fresh_within` seconds, bd's answer if it arrives in time, else the cached
    /// answer adjusted by journaled writes with `read_fallback` naming why; the call
    /// never takes longer than `fresh_within`. Returns `{scope, last_ok_at, basis,
    /// locally_adjusted, ready, read_fallback, missing_rows}`.
    #[pyo3(signature = (phase, fresh_within = None))]
    fn ready<'py>(
        &self,
        py: Python<'py>,
        phase: &str,
        fresh_within: Option<f64>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let s = scope(phase)?;
        let within = fresh_within
            .map(|t| seconds("fresh_within", t))
            .transpose()?;
        let mut request = Map::new();
        request.insert("scope".to_owned(), json!(s.to_string()));
        if let Some(timeout) = within {
            request.insert(
                "fresh_within_ms".to_owned(),
                json!(crate::view::millis(timeout)),
            );
        }
        self.remote_view(
            py,
            Command::Ready,
            Value::Object(request),
            v01(),
            crate::view::ready,
        )
    }

    /// Syncs `phase` (registering it on demand) within `timeout` seconds.
    ///
    /// Returns `{scope, rebuilt, model_current, stored, blocked, deferred, outage}`.
    fn sync<'py>(&self, py: Python<'py>, phase: &str, timeout: f64) -> PyResult<Bound<'py, PyAny>> {
        let s = scope(phase)?;
        let after = seconds("timeout", timeout)?;
        let data = self
            .legacy_data(
                py,
                Command::CacheRefreshScopes,
                json!({ "scopes": [s.to_string()], "timeout_ms": crate::view::millis(after) }),
            )
            .map_err(|error| exchange_err(py, error))?;
        if let Some(error) = data.pointer("/results/0/error")
            && !error.is_null()
        {
            let report = data.pointer("/results/0/report");
            if report.is_none() || report == Some(&Value::Null) {
                return Err(api_err(py, &refresh_error(error)));
            }
        }
        to_py(py, &crate::view::refresh_scope(&data))
    }

    /// Applies pending writes in order (REQ-BDC-0402).
    ///
    /// No entry starts after `start_gate_s` seconds from now and no `bd` call runs past
    /// `hard_s` seconds from now. Returns `{busy, applied, retrying, escalated,
    /// deferred, deferred_in_flight, outage}`.
    fn drain<'py>(
        &self,
        py: Python<'py>,
        start_gate_s: f64,
        hard_s: f64,
    ) -> PyResult<Bound<'py, PyAny>> {
        crate::phase_b::refuse_in_run(py, "drain")?;
        let gate = seconds("start_gate_s", start_gate_s)?;
        let hard = seconds("hard_s", hard_s)?;
        let (gate_ms, hard_deadline_ms) = crate::view::flush_bounds(gate, hard);
        self.remote_view(
            py,
            Command::CacheFlush,
            json!({
                "start_gate_ms": gate_ms,
                "deadline_ms": hard_deadline_ms,
            }),
            v01(),
            crate::view::flush,
        )
    }

    /// One journal entry by `seq`, in any state (REQ-BDC-0908).
    fn entry<'py>(&self, py: Python<'py>, seq: i64) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(
            py,
            Command::JournalGet,
            json!({ "seq": seq }),
            v01(),
            crate::view::journal_get,
        )
    }

    /// Settles an escalated entry with the lead's `note`; returns `None`.
    fn resolve(&self, py: Python<'_>, seq: i64, note: &str, actor: &str) -> PyResult<()> {
        let who = parse_actor(actor)?;
        match self.legacy_data(
            py,
            Command::JournalResolve,
            json!({ "seq": seq, "note": note, "actor": who.as_str() }),
        ) {
            Ok(_) => Ok(()),
            Err(Exchange::Api(error)) => Err(api_err(py, &not_escalated(error))),
            Err(error) => Err(exchange_err(py, error)),
        }
    }

    /// Prunes a phase; returns `{scope, beads_deleted, out_of_scope_swept}`.
    fn prune<'py>(&self, py: Python<'py>, phase: &str) -> PyResult<Bound<'py, PyAny>> {
        let s = scope(phase)?;
        self.legacy_remote(py, Command::CacheEvict, json!({ "scope": s.to_string() }))
    }

    /// The store's status: `{meta, journal, phases, escalated, outage, stale}`.
    fn status<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(
            py,
            Command::CacheStatus,
            json!({}),
            v01(),
            crate::view::status,
        )
    }

    /// Escalated entries not yet announced, as journal-entry dicts.
    fn unannounced_escalations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(
            py,
            Command::JournalList,
            json!({ "state": "escalated", "unannounced": true }),
            v01(),
            crate::view::journal_list,
        )
    }

    /// Records that the escalation `seq` was announced; returns `None`.
    fn mark_announced(&self, py: Python<'_>, seq: i64) -> PyResult<()> {
        self.legacy_remote(py, Command::JournalAnnounce, json!({ "seq": seq }))?;
        Ok(())
    }

    /// The phase's last announced sync-failure cause, or `None`.
    fn sync_alert(&self, py: Python<'_>, phase: &str) -> PyResult<Option<String>> {
        let s = scope(phase)?;
        let data = self.remote_settings(
            py,
            Command::CacheStatus,
            json!({}),
            v01_with(json!({ "sync_alert_of": s.to_string() })),
        )?;
        Ok(data.extract::<Option<String>>().unwrap_or(None))
    }

    /// Sets the phase's sync-failure cause; `None` clears it. Returns `None`.
    fn set_sync_alert(&self, py: Python<'_>, phase: &str, cause: Option<String>) -> PyResult<()> {
        let s = scope(phase)?;
        self.remote_settings(
            py,
            Command::CacheStatus,
            json!({}),
            v01_with(json!({ "sync_alert": { "scope": s.to_string(), "cause": cause } })),
        )?;
        Ok(())
    }

    /// Open work for the stop rule: `{pending, escalated_unannounced}`.
    fn open_work<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(
            py,
            Command::CacheHealth,
            json!({}),
            v01(),
            crate::view::open_work,
        )
    }

    /// The 0.2 namespaces: `cache.beads` and `cache.manage` (`api.rs`).
    ///
    /// Resolved here, not as class attributes, so the 0.1 handle's public names stay
    /// exactly the 0.1 set (`dir(Cache)`); `cache.beads` and `cache.manage` work as
    /// ordinary attributes all the same.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        match crate::phase_b::method(slf, name)? {
            Some(method) => Ok(method),
            None => crate::api::namespace(slf, name),
        }
    }
}

/// Maps an open failure to its Python exception.
///
/// The attributes `kind` and `path` are set from the typed values; if setting one
/// fails, that failure is chained as the exception's `__cause__`.
fn open_err(py: Python<'_>, e: OpenError) -> PyErr {
    let decorate = |err: PyErr, kind: OpenKind, path: Option<&PathBuf>| {
        let set = |value: &Bound<'_, PyBaseException>| -> PyResult<()> {
            value.setattr("kind", kind.as_str())?;
            value.setattr("path", path)?;
            Ok(())
        };
        if let Err(cause) = set(err.value(py)) {
            err.set_cause(py, Some(cause));
        }
        err
    };
    match e {
        OpenError::Config { kind, path, text } => decorate(
            PyValueError::new_err(format!("configuration: {text}")),
            kind.into(),
            path.as_ref(),
        ),
        OpenError::Read { path, text, source } => {
            // `OSError(errno, strerror, filename)` sets `errno` and `filename`
            // from the typed error; an error with no OS code keeps the text.
            let err = match source.raw_os_error() {
                Some(code) => PyOSError::new_err((code, text, path.clone())),
                None => PyOSError::new_err(text),
            };
            decorate(err, OpenKind::Read, Some(&path))
        }
        OpenError::Cache(e) => cache_err(py, &e),
    }
}

fn exchange_err(py: Python<'_>, error: Exchange) -> PyErr {
    match error {
        Exchange::Api(error) => api_err(py, &error),
        Exchange::Closed(not_run) => ClosedError::new_err(closed_message(&not_run)),
    }
}

/// A post that did not return `data`.
enum Exchange {
    /// The daemon refused the command.
    Api(bd_cache_api::ApiError),
    /// The handle is closed.
    Closed(NotRun),
}

/// The `error` object of one `cache refresh scopes` result, as an [`ApiError`].
fn refresh_error(error: &Value) -> bd_cache_api::ApiError {
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("BD_CACHE.INTERNAL");
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the sync failed");
    let kind = error.get("kind").and_then(Value::as_str);
    let details = error
        .get("details")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let fix = error.get("fix").and_then(Value::as_str).map(str::to_owned);
    bd_cache_api::ApiError::from_envelope(kind, code, message, details, fix)
}

/// The advice every closed-handle message ends with.
const REOPEN: &str = "open a new bd_cache_rs.Cache to keep using it";

/// The `ClosedError` text for a verb that did not run.
///
/// Every message ends with how to recover; a `Panicked` one carries the panic message.
fn closed_message(not_run: &NotRun) -> String {
    match not_run {
        NotRun::Closed => format!("the cache is closed; {REOPEN}"),
        NotRun::Panicked(text) => {
            format!("the call failed inside the cache ({text}) and the handle was closed; {REOPEN}")
        }
        NotRun::Poisoned => format!(
            "something panicked while holding the cache and the handle was closed; {REOPEN}"
        ),
    }
}

impl PyCache {
    /// One 0.2 command: decode the keyword request, execute it with the GIL
    /// released, return `data` as Python objects (`api.rs`).
    ///
    /// The request goes through `bd_cache_api::decode` and nothing else, so the
    /// validation, the codes and the data are the CLI's (REQ-BDC-0807).
    pub(crate) fn api_call<'py>(
        &self,
        py: Python<'py>,
        command: Command,
        request: &serde_json::Value,
    ) -> PyResult<Bound<'py, PyAny>> {
        if command == Command::CacheFlush {
            crate::phase_b::refuse_in_run(py, "manage.flush")?;
        }
        decode(command, request).map_err(|e| api_err(py, &e))?;
        self.remote(py, command, request.clone())
    }

    /// Posts a 0.1 verb and returns `data`, or the daemon's error.
    fn legacy_data(
        &self,
        py: Python<'_>,
        command: Command,
        request: Value,
    ) -> Result<Value, Exchange> {
        self.exchange(py, command, request, v01())
    }

    /// Posts a 0.1 verb and converts `data` to Python.
    fn legacy_remote<'py>(
        &self,
        py: Python<'py>,
        command: Command,
        request: Value,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(py, command, request, v01(), |data| data.clone())
    }

    fn exchange(
        &self,
        py: Python<'_>,
        command: Command,
        request: Value,
        settings: Value,
    ) -> Result<Value, Exchange> {
        match py.detach(|| {
            self.inner
                .with(|inner| inner.post_with(command, &request, &settings))
        }) {
            Ok(Ok(data)) => Ok(data),
            Ok(Err(error)) => Err(Exchange::Api(error)),
            Err(not_run) => Err(Exchange::Closed(not_run)),
        }
    }

    /// Posts `request` over the Unix socket and converts `data` to Python.
    fn remote<'py>(
        &self,
        py: Python<'py>,
        command: Command,
        request: Value,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(py, command, request, Value::Null, |data| data.clone())
    }

    /// Posts `request` with `settings` and converts `data` to Python.
    fn remote_settings<'py>(
        &self,
        py: Python<'py>,
        command: Command,
        request: Value,
        settings: Value,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.remote_view(py, command, request, settings, |data| data.clone())
    }

    /// Posts `request` and reshapes `data` before converting it to Python.
    fn remote_view<'py>(
        &self,
        py: Python<'py>,
        command: Command,
        request: Value,
        settings: Value,
        view: fn(&Value) -> Value,
    ) -> PyResult<Bound<'py, PyAny>> {
        match py.detach(|| {
            self.inner
                .with(|inner| inner.post_with(command, &request, &settings))
        }) {
            Ok(Ok(data)) => to_py(py, &view(&data)),
            Ok(Err(error)) => Err(api_err(py, &error)),
            Err(not_run) => Err(ClosedError::new_err(closed_message(&not_run))),
        }
    }

    /// Runs `f` on the handle's own cache with the GIL released; an
    /// [`ApiError`](bd_cache_api::ApiError) raises `CacheError` (the phase-B
    /// methods, `phase_b.rs`).
    pub(crate) fn run_api<F>(&self, py: Python<'_>, f: F) -> PyResult<serde_json::Value>
    where
        F: FnOnce(&mut Inner) -> Result<serde_json::Value, bd_cache_api::ApiError> + Send,
    {
        match py.detach(|| self.inner.with(f)) {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(api_err(py, &e)),
            Err(not_run) => Err(ClosedError::new_err(closed_message(&not_run))),
        }
    }

    /// Runs `f` with the GIL released and maps a typed error to `CacheError`.
    ///
    /// The lock is taken inside the detached section, so a thread waiting for
    /// another thread's verb does not hold the GIL.
    pub(crate) fn run<T, F>(&self, py: Python<'_>, f: F) -> PyResult<T>
    where
        T: Send,
        F: FnOnce(&mut Inner) -> Result<T, ModelError> + Send,
    {
        match py.detach(|| self.inner.with(f)) {
            Ok(done) => done.map_err(|e| cache_err(py, &e)),
            Err(not_run) => Err(ClosedError::new_err(closed_message(&not_run))),
        }
    }

    /// As [`run`](Self::run), then converts the reply to Python objects.
    pub(crate) fn call<'py, T, F>(&self, py: Python<'py>, f: F) -> PyResult<Bound<'py, PyAny>>
    where
        T: Send + Serialize,
        F: FnOnce(&mut Inner) -> Result<T, ModelError> + Send,
    {
        let value = self.run(py, f)?;
        reply(py, &value)
    }
}

#[cfg(test)]
#[cfg_attr(
    unix,
    expect(
        clippy::unwrap_used,
        clippy::panic,
        reason = "test code: a failed unwrap is a test failure"
    )
)]
mod tests {
    use super::*;

    /// A beads repository with just the metadata the store needs.
    ///
    /// The real composition listens on a Unix socket, so this helper and the
    /// test that starts one are Unix-only. Windows still reports
    /// `DAEMON.NOT_RUNNING`.
    #[cfg(unix)]
    fn repo() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join(".beads")).unwrap();
        std::fs::write(
            dir.path().join(".beads").join("metadata.json"),
            r#"{"dolt_database": "panic-test", "project_id": "p-1"}"#,
        )
        .unwrap();
        dir
    }

    #[cfg(unix)]
    fn inner(dir: &std::path::Path) -> Result<(Inner, PathBuf), OpenError> {
        Ok(Inner::from_opened(compose::open(
            dir,
            "bd",
            None,
            Overrides::default(),
        )?))
    }

    #[test]
    fn every_closed_message_says_how_to_recover_and_a_panic_message_carries_the_panic() {
        let cases = [
            NotRun::Closed,
            NotRun::Panicked("disk exploded".to_owned()),
            NotRun::Poisoned,
        ];
        for not_run in &cases {
            assert!(
                closed_message(not_run).ends_with("open a new bd_cache_rs.Cache to keep using it"),
                "{not_run:?}"
            );
        }
        assert!(closed_message(&cases[1]).contains("disk exploded"));
        assert!(closed_message(&cases[2]).contains("something panicked while holding the cache"));
    }

    #[cfg(unix)]
    #[test]
    fn a_panicking_verb_on_a_real_composition_closes_the_slot_and_frees_the_cache_file() {
        let dir = repo();
        let (value, path) = inner(dir.path()).unwrap_or_else(|e| panic!("{e:?}"));
        let slot = Slot::new(value);
        // The file is held while the handle lives.
        assert!(matches!(
            compose::open(dir.path(), "bd", None, Overrides::default()),
            Err(OpenError::Cache(ModelError::StoreInUse { .. }))
        ));
        let outcome = slot.with(|_inner| -> u32 { panic!("a verb panicked") });
        assert_eq!(outcome, Err(NotRun::Panicked("a verb panicked".to_owned())));
        assert!(slot.is_closed());
        // The connection went with the panic: the same file opens again at once.
        let (again, again_path) = inner(dir.path()).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(again_path, path);
        drop(again);
        assert_eq!(slot.with(|_| 1), Err(NotRun::Closed));
    }
}
