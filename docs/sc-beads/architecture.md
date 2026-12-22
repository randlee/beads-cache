# sc-beads Architecture

Status: approved (lead ruling, 2026-10-23). Crate-local decisions (domain code `BEADS`). Repo-level
context: [`../architecture.md`](../architecture.md), ADR-BDC-0004 and
ADR-BDC-0007. Created by sprint a-1.

## Layout

| Module | Contents | Origin |
|---|---|---|
| crate root (`types/`) | `ProjectRef`, `BdRawIssue`, `ListQuery`, `CreatePayload`, `UpdatePayload`, `RelationType`, CLI probe types, filesystem types | btit-types, verbatim |
| `backend`, `error`, `compat`, `detect`, `gates`, `issues`, `parse`, `logging` | btit's traits, `BeadsError`, pure detection / gate / normalization / tolerant-parse logic, the gated `log_*!` macros | btit-beads, verbatim except logging (ADR-BEADS-0001) |
| `cache` | `CacheBackend`, `BeadsCacheError`, `BeadId`, `Actor`, `Edge`, `BlockedRow`, `Fingerprint`, `ScopeFilter`, `SyncCursor`, `Guards`, `MetaValue`, `Patch`, `Refusal` | new |
| `row` (+ generated `row/generated.rs`) | strict `Bead`, `BeadComment`, `BondedFrom`, `DepType`, the pinned fingerprint constants, the validators | new, generated from `tests/fixtures/bd-1.3.1/bd-schema.json` |
| `clock` | `Clock`, `SystemClock`, `Deadline`, RFC 3339 helpers | new |
| `testing` (feature) | `ManualClock`, `FakeBackend`, `bead()`, the `CacheBackend` contract suite and `backend_contract_tests!` | new |

The crate depends on no workspace crate (`../architecture.md`, Boundaries)
and only on serde, serde_json, sha2 and tracing. It does no I/O.

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
