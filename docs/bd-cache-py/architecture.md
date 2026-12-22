# bd-cache-py Architecture

Status: Approved (lead ruling, bc-lead, 2026-10-24). Crate-local decisions (domain code `PY`).
Repo-level context: [`../architecture.md`](../architecture.md). Requirements:
[`requirements.md`](requirements.md). Created by sprint a-8.

`bd-cache-py` is the Python module `bd_cache_rs` (maturin / PyO3). It exposes
the cache in process, so a consumer can call it from its own scheduler
without `sc-runtime`. It is a thin layer: it holds no cache rule, it opens the
concrete composition and converts arguments, replies and errors.

It depends on `bd-cache`, `bd-cache-api` (0.2), `bd-cache-model`, `bd-cache-store`,
`bd-cache-sync`, `sc-bd-cli` and `sc-beads` (the Boundaries table of
[`../architecture.md`](../architecture.md)) and, third party, on `pyo3`, `serde` and
`serde_json` (to convert replies) and `tokio` (the current-thread runtime of `tick()` and the
sync methods, ADR-PY-0006), all through `[workspace.dependencies]`; `serde` and `serde_json` are
allowed third-party dependencies of this crate (lead ruling R3). `dunce` (lead ruling R12) was
dropped by sprint b-8 (ADR-PY-0006, QA-1 amendment): the process-wide `ProjectLocks` set is
`bd-cache-sync`'s, keyed by `sc-bd-cli`'s canonical path.

| Module | Contents |
|---|---|
| `lib` | the `#[pymodule]` `bd_cache_rs._native`: the `Cache` class, `CacheError`, `ClosedError`, `UNREACHABLE`, `CODES`, `CONTRACT_VERSION`, `__version__` |
| `compose` | pure Rust: `open` composes `Cache<SqliteStore, FlockDrainLock, BdCli>` through `bd_cache_sync::compose_tuned` (the one composition root, with `bd-cache-sync`'s process-wide `ProjectLocks`), from `load_repo_config` and the validated keyword overrides |
| `slot` | pure Rust: the closable, mutex-guarded owner of the `Cache` (close, panic handling; poisoning is defensive) |
| `handle` | `PyCache`, the Python `Cache`: argument parsing, the sixteen 0.1 verbs, GIL release |
| `api` | the 0.2 namespaces `Beads` / `Manage` over `bd-cache-api` (ADR-PY-0005) |
| `phase_b` | the phase-B methods of the handle (`tick()`, `schedule_*`, `sync_use_*`, `ingest_scope`, `scope_announce`, `scopes_*`), through `bd-cache-api` or `bd_cache_sync::execute` (ADR-PY-0006) |
| `convert` | `serde_json::Value` to Python objects, JSON text for `write`, seconds to `Duration` |
| `error` | `CacheError`, `ClosedError` and the `BD_CACHE.*` error to exception mapping |
| `python/bd_cache_rs/` | `__init__.py` (re-exports `_native`), `run.py` (`python -m bd_cache_rs.run`, the post-sync hook runner), `sync.py` (`bd_cache_rs.sync.main`, the Python sync row's harness), `_common.py` |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
