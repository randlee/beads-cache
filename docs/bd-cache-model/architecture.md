# bd-cache-model Architecture

Status: approved (lead ruling, 2026-10-23). Crate-local decisions (domain code `MODEL`). Repo-level
context: [`../architecture.md`](../architecture.md). Created by sprint a-1.

The crate is pure (no I/O, no clock): timestamps are passed in as
`sc_beads::Timestamp` values (RFC 3339 UTC, second precision). It depends on `sc-beads`, serde, serde_json and, privately, toml
(ADR-MODEL-0004).

| Module | Contents |
|---|---|
| `op` | `Op`, `replay`, `normalize`, `phase_of`, precondition parse / canonical JSON / `unmet` |
| `pyjson` | `python_json`: Python `json.dumps(sort_keys=True)` text |
| `journal`, `scope`, `state` | journal types, `ScopeId`, `PhaseName` (with `PhaseName::RULE`, the phase-name rule text), store-side state, `BaseEntry` and `StoreStatus`. *From sprint b-7 (ADR-BDC-0013):* `ScopeId(ScopeName)` with `ScopeName::RULE`, `ScopeFilter`, `Scope`, and `LEGACY_SCOPE_PREFIX` in the compatibility module; `PhaseName` goes. Implemented: `scope` holds `ScopeName`, `ScopeId`, `FilterParts` (the unvalidated keys), `Criteria` and `ScopeFilter` (built only by `ScopeFilter::from_parts`, `backend()` the one conversion), and `Scope { id, filter }` (`legacy`, `on_demand`, `holds`, `selects`, `admits`); `compat` holds `LEGACY_SCOPE_PREFIX`, `legacy_scope` and `legacy_label`; `state` gains `SyncState::failing_since` / `notified_since` with `record_result`, `FailingSince`, `LeaseHolder`, `LeaseTake` and `HookState`; `JournalEntry` gains `first_offered_at` (not in the 0.1 dict) |
| `ingest`, `budget` | *Sprint b-7:* `IngestSnapshot` (the strict decoder, the 50 000-row / 64 MiB limits, a bead listed twice refused; REQ-BDC-0726) and `TickBudget` (`budget_ms`, `hook_reserve_ms`, its one constructor; REQ-BDC-0703 as amended) |
| `store`, `sender` | `CacheStore` (with `base_entry`, `has_entries_since`, `mark_announced_within`, `set_sync_alert_within`), `DrainLock` / `DrainGuard`, `EscalationSender` (with `send_within`), `SendError` and `SendErrorKind`, `MEMBER_NAME_RULE` (the member-name rule text). *From sprint b-8 (ADR-SYNC-0008):* `sender` and everything in it are removed |
| `config` | `RepoConfig`, `CacheConfig`, `DrainBudget` and the default constants. *Sprint b-7:* `RepoConfig::scope_tables` (the `[[scope]]` tables, `ScopeTable`) and `RepoConfig::configured_scopes`, the one validation of every configured scope (`ScopeConfigError`); `CacheConfig::scopes` is `Vec<Scope>` |
| `reply`, `call`, `error` | reply shapes (provisional, REQ-BDC-0806 deferred), `CallKind` / `CallFailure`, `CacheError` with its code classification (`UNREACHABLE_CODES`, `ENVELOPE_KEYS`, `is_unreachable`; ADR-MODEL-0002 amendment, a-8). *Sprint b-7:* `CONFIG_INVALID` (a file scope changed through the registry), `INGEST_INVALID` (`IngestReason`), `SCHEDULE_INVALID`, `TICK_RUN_FAILED` (`TickRunReason`) and `TICK_IN_FLIGHT` (REQ-BDC-0729), and `CacheError::outage`, the classification behind `details.outage`; their `to_json` payload keys avoid `reason`, which is `PRECONDITION`'s `/v0` reason |
| `testing` (feature) | `FakeStore`, `FakeDrainLock`, the store contract suite and `store_contract_tests!`. *Sprint b-7:* the suite gains the registry, filter membership, ingest, compare-and-set marking, `first_offered_at`, lease and hook-state rules, which `FakeStore` and `SqliteStore` both pass |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
