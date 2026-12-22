# bd-cache-store Architecture

Status: Approved (lead ruling, bc-lead, 2026-10-24). Crate-local decisions (domain
code `STORE`). Repo-level context: [`../architecture.md`](../architecture.md). Requirements:
[`requirements.md`](requirements.md). Created by sprint a-4.

`bd-cache-store` implements a-1's `CacheStore` and `DrainLock` ports
(`bd-cache-model`) over one SQLite file per dolt database, the file
the baseline Python implementation of BD-CACHE v3 uses. It depends on `bd-cache-model`, `sc-beads`
(also its logging, `sc_beads::logging::tracing`), `sc-cron` (the schedule rows in the
cache file, ADR-BDC-0014), rusqlite (bundled, NFR-BDC-0007), fs4 (the drain lock) and
`serde_json` (the `row_json` and ready-base text), as the Crate Layout of
[`../architecture.md`](../architecture.md) lists them; ADR-STORE-0005, amended by
ADR-BDC-0014, records them with the test-only features.

| Module | Contents |
|---|---|
| `location` | `DoltDatabase`, `ProjectId`, `DatabaseIdentity` (`.beads/metadata.json`, `$BEADS_DIR` aware), `BeadsDirOverride` and `BeadsDirError` (the one validated `$BEADS_DIR`, S49), `CacheLocation`, `beads_dir`, `load_repo_config` and `ConfigLoadError` |
| `schema` | the v3 DDL as the baseline Python implementation runs it, the extension tables, columns and indexes (with ADR-STORE-0006's: `tick_lease`, `hook_state`, `sc_cron_schedule`, the `meta` row `sc_cron_schedule_version`), the membership take-over (ADR-STORE-0001, 0002) |
| `store` | `SqliteStore`: open (settings, version, identity; `open`, `open_with` with an explicit `BeadsDirOverride`, S36/S49, and `open_at`), every `CacheStore` method (the scope registry, `ingest_scope`, failure marking, lease and hook state included, sprint b-7), and `schedule_store()`; the connection and the claim live in one mutex-guarded object shared with the schedule view (ADR-BDC-0014) |
| `schedule` | `CacheScheduleStore`: sc-cron's `ScheduleStore` over the cache's one connection, sc-cron's SQL on the `sc_cron_schedule` table in the cache file, the version row checked before any schedule is served (ADR-BDC-0014, REQ-CRON-0017) |
| `codec` | encoding and validated decoding of stored rows, edges, journal entries, ready bases and timestamps |
| `lock` | `FlockDrainLock` and its guard |
| `registry` | the process-wide claim that keeps one connection per cache file (ADR-STORE-0003) |
| `error` | the one mapping of the store's own failures to `CacheError` (ADR-STORE-0003) |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
