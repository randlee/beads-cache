# bd-cache-sync Architecture

Status: Approved (lead ruling, bc-lead, 2026-10-24), with the corrections of QA round 1 (fix-a-7-1). Crate-local decisions (domain code `SYNC`).
Repo-level context: [`../architecture.md`](../architecture.md). Requirements:
[`requirements.md`](requirements.md). Created by sprint a-7.

`bd-cache-sync` is the bd sync on rows of the sc-cron table in the cache file (ADR-SYNC-0008,
ADR-BDC-0011, ADR-BDC-0014): the built-in row (a Rust job), the Python row (a consumer's script),
the switch between them and the post-sync hook. It composes the core (`bd-cache`), the store
(`bd-cache-store`, with its `CacheScheduleStore`), the `bd` CLI backend (`sc-bd-cli`) and the
scheduler (`sc-cron`). It sends nothing (ADR-BDC-0010). Sprint b-8 replaced the tick modules of
phase a (the phase files, the stop rule, the announcements and the consumer's sender), whose
ADRs below are superseded by ADR-SYNC-0008.

| Module | Contents |
|---|---|
| `payload` | `BUILTIN_ROW`, `PYTHON_ROW`, `SyncRow` (the two names as sc-cron's, built once), `SyncPayload` (one constructor, `decode`, which reads the value in place; `to_json` cannot fail: every path is checked to be UTF-8 when the value is built), `BuiltinPayload` (`Default`), `PythonPayload` (private fields, a `RunTimeout`), `PostSyncHook`, `EnvNames` (the child environment allowlist), `TrustedInterpreter` (absolute regular executable, UTF-8, then `PythonHook::new`; the 5 s import check), `Field` (the refusals' field names) |
| `trust` | `TrustedCacheFile`, the proof value of the trust check (owner = effective uid, not group- or world-writable; Unix), `Untrusted` |
| `lease` | `TickLease` (the RAII guard over the `tick_lease` row; `take` installs its drop-release before the lease exists), `LeaseTaken`, `new_run_id` (`<unix-ms>-<pid>-<counter>`), `LEASE_MARGIN` (the model's row-timeout margin), `hold` / `hold_within` (the cache mutex, its poison policy) |
| `control` | `StopFlag` (with an async `wait`) and `Budget` (the sync and hook deadlines) |
| `run` | `run_builtin` (lease, drain, every scope by its filter, hook, reply; the steps take `&TickLease`), `BuiltinReply`, `HookReport`, `HolderView`, `RunContext` (with `on_demand`), `SharedCache` |
| `hook` | the `bd-cache.run.v1` request (500 escalations, 4 MiB, each built once), the runner over `sc_cron::process` (killed at its deadline, `timeout`, or by the kill flag, `signal`), `ScopeResult`, `ScopeError`, `next_attempt` (the backoff) |
| `python_job` | `PythonSyncJob`: one core (the stop check and the tick, judged and classified with the row's `--env` values redacted, `outcome_of` the one mapping to `RunOutcome`) for the scheduled `Job` and `sync use-python`'s immediate `run_under` |
| `job` | `BuiltinSyncJob`, `sync_resolver` (the per-row `TargetResolver`; it mints each launch's run id and checks trust on the opened cache file), `SyncContext`, `SyncFiles`, `join_idle` |
| `schedule` | `Schedules` / `SystemSchedules`, the one surface: `set`, `show`, `enable`, `clear`, `use_python`, `use_builtin`, `tick`, with serde reply types (`ScheduleSetReply`, `ScheduleShow`, `ShowFlag`, ...), `Rows`, `SyncMode`, `SyncError`, `row_period` |
| `mode_lock` | the cache file's mode lock (`<stem>.mode.lock`, a `flock`): every mode-changing command reads and writes the rows under it |
| `cron` | `Schedules::cron_run` (the worker until a stop or its own end, the grace period, then the kill and the bounded release) and `cron_run_once` (`CronOnce`, its `TICK_RUN_FAILED` with every failed row) |
| `front_end` | `execute` and `FrontEnd`: a decoded front-end verb of the contract run over `Schedules`, its request mapped to the inputs and its errors to `ApiError` once, the suggested action worded per front end |
| `history` | `RowHistory` (a row's run id, consecutive failures and first failure, typed, from its `sync_run` record) and the run recorder |
| `text` | `Redactor` (the row's `--env` values, read once, replaced by `<redacted:NAME>` in every child-derived text) and `cut` |
| `compose` | `compose` / `compose_with` / `compose_with_config` / `compose_with_config_and_backend` / `compose_tuned` (the one composition root, which `bd-cache-py` uses too): the real `SqliteStore` + `FlockDrainLock` + `BdCli` cache of a repository, with its `cache_path`, `beads_dir` (`bd_cache_store::beads_dir`), `repo_root` and `ScheduleTable` (a `STORE_FAILED` before any work when the file's `sc_cron_schedule_version` row names another version, the table's error kept as its source), and `into_schedules`; the `$BEADS_DIR`, lock-set and clock rules of phase a (S34, S36, S40, S44, S48, S49, S54, S72) are unchanged |

Dependencies: ADR-SYNC-0006, as amended by ADR-SYNC-0008.

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
