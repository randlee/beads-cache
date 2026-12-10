//! Python bindings for bd-cache (maturin / `PyO3`): the native module `bd_cache_rs._native`.
//!
//! The package `bd_cache_rs` is maturin's mixed layout (ADR-PY-0006): this
//! crate is its native module `_native`, and `python/bd_cache_rs/` holds
//! `__init__.py` (re-exporting every name, with the same `__all__`,
//! `__version__` and `CONTRACT_VERSION`), `run.py` (`python -m
//! bd_cache_rs.run post_sync <module:function>`, the post-sync hook's entry)
//! and `sync.py` (`bd_cache_rs.sync.main(func)`, a consumer's sync script's
//! harness). `import bd_cache_rs` and every exported name work unchanged.
//!
//! The module exposes the `Cache` class as a client of the `bd-cache-daemon`
//! Unix socket (REQ-BDC-0910, ADR-BDC-0017). It does not open the cache file
//! and it does not compose `Cache<SqliteStore, FlockDrainLock, BdCli>`. The
//! 0.1 verbs are `get`, `refresh`, `write`, `list`, `ready`, `sync`, `drain`,
//! `entry`, `resolve`, `prune`, `status` and the announcement state
//! `unannounced_escalations`, `mark_announced`, `sync_alert`,
//! `set_sync_alert` and `open_work`.
//!
//! - A 0.1 verb posts JSON that `bd_cache_api::decode` accepts and reshapes
//!   the contract `data` back to the 0.1 object (`view`).
//! - A typed error raises `bd_cache_rs.CacheError` carrying `code`, `detail`,
//!   `fix`, `reason` and the payload (`error`); a bad argument raises
//!   `ValueError`. The daemon's envelope is rebuilt with
//!   `ApiError::from_envelope`, so the code stays `BD_CACHE.NOT_CACHED` rather
//!   than `BD_CACHE.INTERNAL`.
//! - Since 0.2 `cache.beads.*` and `cache.manage.*` post the contract's
//!   commands (`api`): the request is the keyword arguments and goes through
//!   `bd_cache_api::decode` on both sides. `bd_cache_rs.CONTRACT_VERSION` is
//!   the contract version they implement.
//! - The phase-B methods (`tick`, `schedule_*`, `sync_use_*`, `ingest_scope`,
//!   `scope_announce`, `scopes_*`; `phase_b`) post the same socket. The daemon
//!   owns the cache file and `bd` (ADR-PY-0006, ADR-BDC-0017).
//!   `bd_cache_rs.CODES` lists every code.
//! - The handle sits behind a mutex, so any thread may use it, and releases the
//!   GIL while a verb waits on the daemon (`handle`; ADR-CORE-0001,
//!   ADR-PY-0003). The mutex is process-local: it does not lock the file.
//!
//! Documentation: `docs/bd-cache-py/requirements.md` and `architecture.md`.
//!
//! This crate is a `PyO3` extension module: build it with maturin
//! (`crates/bd-cache-py/pyproject.toml`). Its Rust tests need a Python
//! interpreter to link against, so the workspace `ci.yml` leaves the crate out
//! and `.github/workflows/python.yml` is its gate.

#![deny(missing_docs)]
#![allow(
    dead_code,
    clippy::needless_pass_by_value,
    clippy::redundant_closure,
    clippy::redundant_closure_for_method_calls,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing,
    reason = "the Unix-socket handle keeps the 0.1 method shapes; the daemon owns the file"
)]

mod api;
mod compose;
mod convert;
mod error;
mod handle;
mod phase_b;
mod slot;
mod view;

use pyo3::prelude::*;

/// bd-cache over the daemon socket: the cache of a beads repository (REQ-BDC-0910).
#[pymodule]
#[pyo3(name = "_native")]
fn native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<handle::PyCache>()?;
    error::register(m)?;
    api::register(m)?;
    m.add("__version__", handle::VERSION)?;
    m.add("UNREACHABLE", error::unreachable(m.py())?)?;
    m.add("CODES", error::codes(m.py())?)?;
    m.add_function(wrap_pyfunction!(phase_b::set_in_run, m)?)?;
    Ok(())
}
