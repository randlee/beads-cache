# bd-cache Architecture

Status: approved (lead ruling, 2026-10-23). Crate-local decisions (domain code `CORE`). Repo-level
context: [`../architecture.md`](../architecture.md). Created by sprint a-1.

## Index

| Document | Owner | Carries |
|---|---|---|
| this file | a-1 | layout, shared helpers, ADR-CORE-0001 (threading), ADR-CORE-0002 (skeleton) |
| [`write-path.md`](write-path.md) | a-5 | the write path's REQ-CORE and ADR-CORE entries (`write`, `drain`) |
| [`read-path.md`](read-path.md) | a-6 | the read path's REQ-CORE and ADR-CORE entries (`get`, `entry`, `refresh`, `list`, `ready`, `sync`, `resolve`, `prune`, `status`), including the ready adjustment table |

Requirements: [`requirements.md`](requirements.md).

## Layout

`Cache<S: CacheStore, L: DrainLock, B: CacheBackend>` owns its config,
store, lock, backend and an `Arc<dyn Clock>` shared with the backend. The
crate depends only on `bd-cache-model` and `sc-beads`, never the store or
`sc-bd-cli`.

| File | Owner | Contents |
|---|---|---|
| `lib.rs` | a-1 | `Cache`, `new`, the public verbs (each delegates to its module), the store passthroughs (`unannounced_escalations`, `mark_announced`, `sync_alert`, `set_sync_alert`, `open_work`), `clock()` (a-7: the clock the cache and backend share), `scope_synced` (a-7, S30: one `sync_state` row through the port), `mark_announced_within` and `set_sync_alert_within` (a-7, S33: the bounded passthroughs of the two marker writes), `CLOSED_STATUS`, the `testing` hooks |
| `outage.rs` | a-1 | `call`, `classify`, `note_unavailable`, `note_ok` |
| `view.rs`, `backend_check.rs`, `miss.rs` | a-1 | `current_view`, `run`, `fill` |
| `write.rs`, `drain.rs` | a-5 | write path and drain (`docs/bd-cache/write-path.md`); b-1: `write_returning`, with `write` over the same journaling |
| `get.rs`, `refresh.rs`, `list.rs`, `sync.rs`, `ready.rs`, `resolve.rs`, `prune.rs`, `status.rs` | a-6 | read path (`docs/bd-cache/read-path.md`); b-1: `GetReply.scope` and `entry_by_key` (`get.rs`), `journal_counts` (`status.rs`) |
| `tests/common/` | a-1 | `World` (the Python suite's world) and fixtures |
| `tests/helpers_*.rs` | a-1 | helper tests |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
