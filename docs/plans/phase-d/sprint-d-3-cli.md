---
phase: d
status: planned
id: d-3
closure_type: integration
target_boundary: contract CLI over the daemon, then the crates/ fold
track: cli
wave: 3
branch: sprint/d-3-cli
worktree: sprint/d-3-cli
recommended_agent: rust-developer
recommended_model: opus
vertical_rationale: >
  The contract CLI is the composition root over the daemon d-2 serves.
  The fold into crates/ is the same sprint: the root workspace cannot
  member a crate named sc-cron and also depend on registry sc-cron 0.5.0,
  and app/ is deleted only after the public crates are in crates/.
  A following fold sprint would lengthen d-1 → d-2 → d-3.
must_follow:
  - d-2
parallel_safe: []
requirements:
  owns: []
  constrained_by:
    - REQ-BDC-0722
    - REQ-BDC-0723
    - REQ-BDC-0724
    - REQ-BDC-0801
    - REQ-BDC-0802
    - REQ-BDC-0803
    - REQ-BDC-0805
    - REQ-BDC-0807
    - REQ-BDC-0810
    - REQ-BDC-0813
    - REQ-BDC-0910
    - NFR-BDC-0002
    - NFR-BDC-0004
    - NFR-BDC-0005
    - NFR-BDC-0007
    - REQ-STORE-0007
    - REQ-CLI-0006
    - REQ-CLI-0007
    - REQ-CLI-0008
    - REQ-CLI-0012
    - REQ-PY-0001
    - REQ-PY-0002
    - REQ-PY-0003
    - REQ-PY-0004
    - REQ-PY-0005
    - REQ-PY-0006
    - REQ-PY-0007
    - REQ-PY-0008
    - REQ-PY-0010
    - REQ-PY-0011
    - REQ-PY-0012
    - REQ-PY-0013
    - REQ-PY-0014
    - REQ-CRON-0001
    - REQ-CRON-0002
    - REQ-CRON-0003
    - REQ-CRON-0004
    - REQ-CRON-0005
    - REQ-CRON-0006
    - REQ-CRON-0007
    - REQ-CRON-0008
    - REQ-CRON-0009
    - REQ-CRON-0010
    - REQ-CRON-0011
    - REQ-CRON-0012
    - REQ-CRON-0013
    - REQ-CRON-0014
    - REQ-CRON-0015
    - REQ-CRON-0016
    - REQ-CRON-0017
    - REQ-CRON-0018
    - REQ-BDC-0720
    - REQ-BDC-0730
    - REQ-BDC-0812
    - REQ-CORE-0001
    - REQ-CORE-0002
    - REQ-CORE-0003
    - REQ-CORE-0004
    - REQ-API-0001
    - REQ-API-0002
    - REQ-API-0003
    - REQ-API-0004
    - REQ-API-0005
    - REQ-API-0006
    - REQ-API-0007
    - REQ-API-0008
    - REQ-CLI-0001
    - REQ-CLI-0002
    - REQ-CLI-0003
    - REQ-CLI-0004
    - REQ-CLI-0005
    - REQ-CLI-0009
    - REQ-CLI-0010
    - REQ-CLI-0011
    - REQ-MODEL-0001
    - REQ-MODEL-0002
    - REQ-MODEL-0003
    - REQ-MODEL-0004
    - REQ-MODEL-0005
    - REQ-STORE-0001
    - REQ-STORE-0002
    - REQ-STORE-0003
    - REQ-STORE-0004
    - REQ-STORE-0005
    - REQ-STORE-0006
    - REQ-STORE-0008
    - REQ-SYNC-0001
    - REQ-SYNC-0004
    - REQ-SYNC-0005
    - REQ-SYNC-0010
    - REQ-SYNC-0012
    - REQ-SYNC-0013
    - REQ-BEADS-0001
    - REQ-BEADS-0002
    - REQ-BEADS-0003
    - REQ-BEADS-0004
    - REQ-BEADS-0005
    - REQ-BDCLI-0001
    - REQ-BDCLI-0002
    - REQ-BDCLI-0003
    - REQ-BDCLI-0004
    - REQ-BDCLI-0005
    - REQ-BDCLI-0006
    - REQ-BDCLI-0007
    - REQ-BDCLI-0008
    - REQ-BDCLI-0009
adrs:
  - ADR-BDC-0006
  - ADR-BDC-0009
  - ADR-BDC-0011
  - ADR-BDC-0014
  - ADR-BDC-0015
  - ADR-BDC-0017
  - ADR-CLI-0001
  - ADR-CLI-0002
  - ADR-CLI-0003
  - ADR-CLI-0004
  - ADR-CLI-0005
  - ADR-API-0001
  - ADR-PY-0001
  - ADR-PY-0003
  - ADR-PY-0006
  - ADR-STORE-0001
  - ADR-STORE-0002
  - ADR-STORE-0003
  - ADR-STORE-0005
  - ADR-STORE-0006
  - ADR-SYNC-0001
  - ADR-SYNC-0002
  - ADR-SYNC-0006
  - ADR-SYNC-0008
owned_paths:
  - "app/crates/cli/**"
  - "app/crates/daemon/Cargo.toml"
  - "app/crates/daemon/src/lib.rs"
  - "app/crates/daemon/src/routes.rs"
  - "app/crates/daemon/src/bdc.rs"
  - "app/crates/daemon/tests/bdc_routes.rs"
  - "app/crates/api-types/**"
  - "crates/bd-cache/**"
  - "crates/bd-cache-api/**"
  - "crates/bd-cache-cli/**"
  - "crates/bd-cache-model/**"
  - "crates/bd-cache-store/**"
  - "crates/bd-cache-sync/**"
  - "crates/bd-cache-daemon/**"
  - "crates/bd-cache-py/**"
  - "crates/sc-beads/**"
  - "crates/sc-bd-cli/**"
  - "crates/sc-cron/**"
  - "docs/bd-cache-daemon/**"
  - "docs/architecture.md"
  - "docs/requirements.md"
  - "docs/bd-cache-store/requirements.md"
  - "docs/bd-cache-cli/requirements.md"
  - "docs/bd-cache-cli/contract.md"
  - "docs/bd-cache-py/requirements.md"
  - "docs/bd-cache-py/architecture.md"
  - "docs/bd-cache-cli/architecture.md"
  - "docs/bd-cache-store/architecture.md"
  - "docs/bd-cache-sync/architecture.md"
  - "docs/sc-cron/requirements.md"
  - "Cargo.toml"
  - "Cargo.lock"
paths_to_delete:
  - "app/"
  - "crates/sc-cron/"
---

# Sprint d-3 — beads-cache CLI on the scaffold CLI

## Binding owner instruction

Binding owner instruction: [intent.md](intent.md). Copy sources for this sprint are in Deliverables. Sprint count, width, schema, and `user_version` stay as intent and the phase wave table state them.

## Outcome

`bd-cache` and `bdc` stay the current binaries and the current `docs/bd-cache-cli/contract.md` (contract version 0.2.0). No renamed command, no new envelope, no removed public type. The seam is transport: a Unix release build sends every cache operation to the daemon over a Unix socket (`sc-transport` UDS from sc-runtime `v0.5.0`) and does not default to TCP. Windows binds `tcp:127.0.0.1` only, publishes the bound port in the endpoint file, and rejects `uds:`. The CLI does not open SQLite. Cron stays the scaffold's `sc_cron_schedules` on registry `sc-cron` 0.5.0. After the current CLI tests pass against that daemon, this sprint folds the finished public crates into `crates/` under their existing names, adds `crates/bd-cache-daemon`, deletes local `crates/sc-cron` and `app/`, and leaves one root workspace.

Create `app/crates/cli/src/bdc.rs` and `app/crates/daemon/src/bdc.rs`. d-1 does not leave stubs there. This sprint points the current command set at the daemon, registers the contract route, and folds the crate. `app/crates/api-types/**` changes only when this route needs a type that crate still holds; if those files do not change, leave them. This sprint adds the `bd-cache-daemon` crate-layout row. It deletes feature `sc-cron-0-2` when local `crates/sc-cron` is deleted, and it may edit `crates/bd-cache-sync/tests/**` and the modules that were gated by that feature to finish their port onto `Cron<SharedDb>`. That is not a deletion-only edit. Do not edit the scaffold `sc_config::load` path, the schema crate, or `sync_job.rs`. Do not put back a hand-rolled reader for `.beads/bd-cache.toml`. The daemon's `FileSource` layers from d-2 stay the beads-file read. Bring every current test under `crates/bd-cache-cli/tests/` with the CLI. Edit a test only so the transport goes to the daemon, except the five-field test-file edits in deliverable 1. The cron expression grammar is the scaffold parser, and that is the one public narrowing. Do not add `app/crates/cli/tests/contract/**` as a replacement suite. The same rule covers the current tests of `bd-cache`, `bd-cache-api`, `bd-cache-model`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`: they move with those crates at the fold, and their public APIs stay. The moved suites run after the fold. Do not create `docs/bd-cache-daemon/requirements.md`. The daemon crate's requirement trace is the existing repo ids named in ADR-BDC-0017, and that is the exception to the quality-policy per-crate requirements file.

Path-linked crates (`bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, `sc-bd-cli`) are not given new cache behavior. This sprint owns their paths so the fold keeps those package names and does not add another one. `crates/bd-cache-py` stays that path. Its disposition is deliverable 6. This is not a wheel: this sprint does not publish one, and the crate must not gain a dependency that opens the daemon's file.

## Deliverables

Copy sources are named on the items below. The fold destinations are the table in item 6. The phase plan points here and does not restate that table.

1. Copy-then-adapt the CLI transport from `crates/bd-cache-cli/src/commands/mod.rs`, `crates/bd-cache-sync/src/front_end.rs` (`execute`, `execute_api`, `FrontEnd::api_error`), and `crates/bd-cache-cli/src/commands/{cron,schedule,sync,tick}.rs` (`REQ-CLI-0006`). Binaries `bd-cache` and `bdc` (`REQ-BDC-0805`). Argv becomes one JSON request. The CLI calls `bd_cache_api::decode` for every command, including cron, so `USAGE` stays on the CLI (`REQ-BDC-0807`, `REQ-CLI-0006`). The socket carries that original request JSON. The daemon calls `decode`. The CLI does not POST an already-decoded `Request`. It does not open the cache. One sc-command envelope on stdout for success, failure, and usage (`REQ-BDC-0801`). `--help` stays text on a TTY. Default format is `json`. Logs go to stderr. `docs/bd-cache-cli/contract.md` gains one changelog line in §10 and no new §4 error row. The help string copied from `crates/bd-cache-cli/src/commands/schedule.rs` (`The cron expression (five-, six- or seven-field, UTC).`) no longer says five-field is accepted. Six-field, seven-field, and `@macro` follow registry `sc-cron` 0.5.0 `CronExpr::parse` (`REQ-CRON-0015`, amended in place by d-2). A five-field expression is rejected as `SCHEDULE_INVALID` (`InvalidCron`). The error shows the six-field form of the expression it rejected. This is the only list of the five-field test-file edits: the five-field success assertions change to a six- or seven-field equivalent, and every other assertion stays, in `crates/bd-cache-cli/tests/sync_process.rs` (the `"0 0 1 1 *"` cases), `crates/bd-cache-cli/tests/tree_kill.rs` (the same), `crates/bd-cache-py/tests/test_run.py`, `crates/bd-cache-py/tests/test_switch.py`, `crates/bd-cache-py/tests/test_schedule.py`, and `crates/bd-cache-py/tests/test_cli_e2e.py`. Do not add a contract sprint. A Unix release build connects with the UDS and does not open a TCP port. Windows connects to `tcp:127.0.0.1` and does not listen beyond loopback.
2. Group (a) beads and group (b) cache, as contract §1 (`REQ-BDC-0801`, `ADR-BDC-0009`, `ADR-BDC-0015`). That includes `cache cron run`, `cache tick`, `cache schedule`, `cache sync`, and `cache scopes`. `cron run` and `tick` ask the daemon to run the d-2 Rust sync job. `cache schedule set|show|enable|disable|clear` and `sync use-python|use-builtin` are d-2 acceptance criterion 10: this sprint sends the original request JSON, the daemon calls `decode`, and the daemon reads and writes `sc_cron_schedules`. On a not-yet-migrated file, `schedule set` is the d-2 repair (acceptance criterion 12): it updates the expression in `sc_cron_schedule` and does not migrate the file. They do not open the file and do not construct `SqliteStore`. The current command names stay, including `sync use-python`. This sprint does not add Monty hook behavior or `PythonInvoker` work, and it does not publish a wheel.
3. Exits are the contract's 0, 2, and 3 (`REQ-BDC-0802`, `REQ-CLI-0007`). `bdc` starts the daemon on first use when it is not already running. A Unix release build uses the UDS. Windows uses `tcp:127.0.0.1`. Python `Cache` does the same for its verbs. That is who starts the daemon in this phase. After that start, callers reach the cache only through the daemon. A start that fails is `DAEMON.NOT_RUNNING`, kind `unavailable`, retryable yes, exit 3. That code is a client transport error, not an `ApiError` and not a contract §4 row, because the CLI has not reached the daemon on its endpoint. The record lives in `docs/bd-cache-daemon/architecture.md` (deliverable 7) and cites ADR-BDC-0017. Do not add a §4 row to `docs/bd-cache-cli/contract.md`. Do not stop emitting the code. Do not use the scaffold example's exit 1, text default, or widget HTTP commands. A daemon that starts with no client stays deferred. Leaving every existing caller on exit 3 with no first-use start would be a behaviour change; first-use start is the ruling that avoids it.
4. Flags, `BD_CACHE__*` env, and `.beads/bd-cache.toml` follow contract §2 (`REQ-BDC-0810`, `REQ-CLI-0008`). This check is constrained_by evidence for REQ-BDC-0810, not a second root. The acceptance root is d-2 criterion 9. The CLI sends the resolved repository settings to the daemon. The daemon still reads the toml and `metadata.json` with the d-2 `FileSource` layers. The CLI does not call `sc_config::load` for those files (`load` cannot take an explicit path, and the contract forbids that call). The CLI does not treat `config/default.json` as `bd-cache.toml`. A missing `bd-cache.toml` is valid. A `bd` key is still ignored.
5. The daemon route is registered from `app/crates/daemon/src/routes.rs` and implemented in `app/crates/daemon/src/bdc.rs`. Wire it from `app/crates/daemon/src/lib.rs`. The route closes over the daemon state d-2 left: `Schedules` over `Cron<SharedDb>`, the cache on that `SharedDb`, `SyncFacts`, and the daemon's `StopFlag`. `Request::CronRun` calls the adapted logic copied from `crates/bd-cache-cli/src/commands/cron.rs`, not `execute`. Other front-end verbs call `execute`. Every other request calls `execute_api`. `execute` and `execute_api` already return `ApiError`. The daemon wraps that value in the envelope. It does not call `FrontEnd::api_error` on those returns. Widget routes stay unregistered. `app/crates/api-types/**` changes only if this route needs a type that crate still holds. The socket carries the original request JSON. The daemon calls `bd_cache_api::decode`. `decode` is the only constructor.

   Signature. The CLI may call `bd_cache_api::decode` locally for `USAGE`. It POSTs the original request JSON to one route, `POST /ops/bdc`. It does not POST an already-decoded `Request`. The daemon calls `decode` and returns an sc-command envelope.

   ```rust
   // The CLI may decode locally for USAGE. It does not POST an already-decoded Request.
   // It does not call compose or open SQLite.
   // POST /ops/bdc
   // request:  the original request JSON
   // The daemon calls decode. decode is the only constructor (ADR-API-0001).
   let decoded = bd_cache_api::decode(command, &request_json)?;
   // response: { "version": "1", "ok": true, "data": <Value> }
   //       or  { "version": "1", "ok": false,
   //             "error": { "kind", "code", "message", "details", "suggested_action" } }

   // The route closes over daemon state:
   //   schedules: Schedules over Cron<SharedDb>
   //   cache: the cache on that SharedDb
   //   facts: SyncFacts from sync_facts
   //   stop, hurry: the daemon's StopFlags (shutdown sets them)
   // command.is_front_end() is bd_cache_api::Command::is_front_end.
   // Request::CronRun uses the adapted body of
   // crates/bd-cache-cli/src/commands/cron.rs. It does not call execute.
   // Before the fold the calls are the daemon-local sync module (`crate::sync::execute` and `crate::sync::execute_api`). The fold rewires them to `bd_cache_sync::` when those modules move into `crates/bd-cache-sync`. Do not add a path dependency on root `bd-cache-sync` that d-2 forbids.
   let result: Result<Value, ApiError> = if command.is_front_end() {
       if let Request::CronRun(req) = &decoded {
           if req.once() {
               // AC 5: `bdc cache cron run --once`
               let once = schedules.cron_run_once(stop.clone()).await.map_err(|e| {
                   FrontEnd::Cli.api_error(&e) // CacheError from cron_run_once only
               })?;
               match once.error() {
                   Some(e) => Err(e),
                   None => Ok(once.data()),
               }
           } else {
               let timeout = Duration::from_millis(req.shutdown_timeout_ms());
               let stopped = schedules
                   .cron_run_hurried(stop.clone(), hurry.clone(), timeout, || {
                       // commands/cron.rs: signals.kill_bd() when the shutdown bound expires
                   })
                   .await;
               Ok(json!({
                   "once": false,
                   "stopped": true,
                   "drained": stopped.drained,
                   "idle": stopped.idle,
               }))
           }
       } else {
           crate::sync::execute(&schedules, &decoded, &stop, FrontEnd::Cli).await
       }
   } else {
       crate::sync::execute_api(&schedules, &mut cache, &decoded, &facts)
           .map(|data| data.to_json())
   };
   // execute and execute_api already return ApiError. The daemon wraps that
   // value in the envelope. It does not call FrontEnd::api_error on them.
   // The CLI prints that envelope and exits the code already on the error:
   //   USAGE -> exit 2
   //   any other typed error -> exit 3
   // A connection failure never reaches this route. The CLI writes
   // DAEMON.NOT_RUNNING, kind unavailable, retryable yes, exit 3.
   ```

6. After the contract checks pass, fold every public crate into `crates/` under its existing name. Finished package names: `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `bd-cache-daemon`, `sc-beads`, and `sc-bd-cli`. Do not add a package name outside that list. The scaffold crate mapping is this table.

   | Scaffold crate | Destination | Action |
   |---|---|---|
   | api-types | `crates/bd-cache-api` | merge. Widget types are already gone. The contract `Request` stays the copied `bd-cache-api`. Merge a leftover scaffold HTTP type only when deliverable 5 needs it. |
   | service | `crates/bd-cache` | merge. Widget service calls are already gone. Cache operations stay the copied `bd-cache`. The daemon route calls the adapted `commands/cron.rs` logic for `Request::CronRun`, `execute` for the other front-end verbs, and `execute_api` for the rest. No new package. |
   | schema | `crates/bd-cache-store` | merge. v3 DDL stays the copied `crates/bd-cache-store/src/schema.rs` text inside the store crate. The scaffold schema package does not remain. |
   | store-sqlite | `crates/bd-cache-store` | overwrite. The generated store role takes this name. `SharedDb` replaces `SqliteStore` as the opener. |
   | cli | `crates/bd-cache-cli` | merge. See the next paragraph. |
   | daemon | `crates/bd-cache-daemon` | move. |

   Generated `app/crates/cli` merges with copied `crates/bd-cache-cli` like this. Keep the generated binary shell that talks over the UDS and does not link rusqlite. Do not default that shell to TCP. Replace its command dispatch with the copied `commands/` modules (`REQ-CLI-0006`), adapted so `commands/mod.rs` sends the original request JSON instead of calling `compose`. The fold uses crates.io `sc-command` 0.5.0. Amend ADR-CLI-0001: that dependency replaces the git dependency on sc-runtime tag `v0.1.0`. The copied tests move with the crate. Do not keep `compose*` as the in-process opener.

   The root workspace today pins rusqlite 0.41 (`Cargo.toml`). The scaffold store and registry `sc-cron` 0.5.0 use rusqlite 0.43. The fold unifies the root workspace on 0.43. One rusqlite remains after local `crates/sc-cron` is deleted.

   Names at the fold:

   | Name | What happens |
   |---|---|
   | `SqliteStore` | Leaves with its dependents. The daemon opens `SharedDb`. `bd_cache_sync::compose*` is removed. `bd-cache-py` does not name `SqliteStore`. |
   | `FlockDrainLock` | Stays as the name of the flock `DrainLock` on the daemon's store. It is not the SQL connection. `handle.rs`, `compose.rs`, and `phase_b.rs` do not call it after the fold. |
   | `load_repo_config` | Leaves. The reader is the d-2 `FileSource` loader. Dependents stop calling it. |
   | `beads_dir` | Stays as the name of the path rule. |
   | `CacheScheduleStore` | Leaves with feature `sc-cron-0-2`. Live schedule access is `Cron<SharedDb>`. `bd-cache-py` does not call it after the fold. |

   `bd-cache-py` is not copied as-is. The public Python interface and its tests stay. The verbs do not become a typed "daemon required" error. `handle.rs`, `compose.rs`, and `phase_b.rs` call the daemon over the UDS for `tick`, `schedule_*`, and `sync_use_*`, using the same public function names: `tick`, `schedule_set`, `schedule_show`, `schedule_enable`, `schedule_disable`, `schedule_clear`, `sync_use_python`, and `sync_use_builtin`. `SqliteStore`, `FlockDrainLock`, `CacheScheduleStore`, and `compose_tuned` are not what those files call after the fold. The crate must not open the daemon's `SharedDb` file. `cargo build -p bd-cache-py` stays the gate. This is not a wheel.

   After d-3, `bd_cache_sync::compose`, `compose_with`, `compose_with_config`, `compose_with_config_and_backend`, and `compose_tuned` are removed. They are not reduced to the HTTP client. The CLI sends the original request JSON. The daemon calls `decode`. The Python crate's own `compose.rs` is the UDS open for `Cache(...)`.

   | File | Disposition |
   |---|---|
   | `crates/bd-cache-py/src/compose.rs` | Calls the daemon over the UDS for the public open (`Cache(...)`). Does not call `load_repo_config`, `bd_cache_sync::compose_tuned`, or open `SqliteStore`. Does not open the daemon's `SharedDb` file. |
   | `crates/bd-cache-py/src/handle.rs` | `PyCache` / `Inner` no longer holds `SharedCache<SqliteStore, FlockDrainLock, BdCli>` or `ScheduleTable`. The handle is the UDS client. It does not call `SqliteStore`, `FlockDrainLock`, `CacheScheduleStore`, or `compose_tuned`. |
   | `crates/bd-cache-py/src/phase_b.rs` | `tick`, `schedule_set`, `schedule_show`, `schedule_enable`, `schedule_disable`, `schedule_clear`, `sync_use_python`, and `sync_use_builtin` keep those names and call the daemon over the UDS. They do not call `bd_cache_sync::execute` over `CacheScheduleStore`, and they do not return a typed "daemon required" error in place of the verb. |

   Delete `app/` and local `crates/sc-cron`. Delete feature `sc-cron-0-2` in that same step. In `docs/sc-cron/requirements.md`, record this status. Registry `sc-cron` 0.5.0 keeps REQ-CRON-0015, REQ-CRON-0017, and REQ-CRON-0018 as amended. REQ-CRON-0013 and REQ-CRON-0014 stay as amended by d-2. The local-crate ids the registry scheduler does not keep, REQ-CRON-0001 through REQ-CRON-0012 and REQ-CRON-0016, are marked superseded. Those ids name the local 0.2.0 API (`ScheduleSpec`, `Scheduler`, `SqliteScheduleStore`, generation fencing, jitter, missed-tick replay, `TargetResolver`, and the crate's own SQLite file), which registry `sc-cron` 0.5.0 does not keep. Move the 0.5.0-facing modules from `app/crates/daemon/src/sync/` into `crates/bd-cache-sync`, and declare registry `sc-cron` 0.5.0 on root `crates/bd-cache-sync/Cargo.toml` only in this step. Amend ADR-STORE-0005 in that same fold: `SharedDb` / `sc-runtime-db-sqlite` replaces the `SqliteStore` dependency list, and `CacheScheduleStore`'s `sc-cron` edge is dropped. Amend ADR-SYNC-0006: this sprint deletes `sc-cron-0-2` and declares that registry dependency. d-3 may edit `crates/bd-cache-sync/tests/**` and the modules that were gated by `sc-cron-0-2` to finish that port onto `Cron<SharedDb>`. That is not a deletion-only edit. The root workspace then depends on crates.io `sc-cron` 0.5.0 and members one copy of each public crate.
7. Create `docs/bd-cache-daemon/architecture.md`, and add the crate-layout row plus the per-crate index link in `docs/architecture.md`. Do not create `docs/bd-cache-daemon/requirements.md`. No new `REQ-BDC` id. The daemon crate's requirement trace is the existing repo ids named in ADR-BDC-0017, and that is the exception to the quality-policy per-crate requirements file. The row and that architecture doc name the crate-level decision: the daemon is the only opener, `bd-cache-store` is the `SharedDb` store, and the decision is ADR-BDC-0017. In `docs/bd-cache-daemon/architecture.md`, record `DAEMON.NOT_RUNNING` as a client transport error, kind `unavailable`, retryable yes, exit 3, because the CLI has not reached the daemon on its endpoint (the Unix socket on a Unix release build; the published `tcp:127.0.0.1` port on Windows). It is not an `ApiError` and not a contract §4 row. Do not add a §4 row to `docs/bd-cache-cli/contract.md`. Do not stop emitting the code. d-1 acceptance criterion 5 grades the generated CLI, which does not start the daemon. Acceptance criterion 4 below grades a failed first-use start.

## Planned amendments

This sprint applies these in-place amendments. No new ids. This planning pass does not edit the requirements files. Do not keep the old in-process opener.

**REQ-CRON-0015.** Listed here because the help string and the five-field test-file edits in deliverable 1 follow it. d-2 writes the in-place amendment: five-field input is rejected; six-field, seven-field, and `@macro` follow registry `sc-cron` 0.5.0 `CronExpr::parse`.

**REQ-STORE-0007.** `load_repo_config` is not the reader. The daemon reads `.beads/bd-cache.toml` and `metadata.json` with the d-2 `FileSource` layers. Dependents stop calling `load_repo_config`.

**REQ-CLI-0008.** Precedence stays flag, then `BD_CACHE__*` env, then `.beads/bd-cache.toml`, then the default. The CLI does not open that configuration through `load_repo_config` or `bd_cache_sync::compose_with_config`. It sends the resolved settings to the daemon over the UDS.

**REQ-CLI-0006.** The CLI calls `decode` for every command, including cron. The daemon calls `execute` for front-end verbs other than `Request::CronRun`. `cron run --once` and `cron run` hurried use the adapted `commands/cron.rs` body and do not call `execute`.

**REQ-PY-0001.** The handle is the UDS client. The daemon holds the database connection. A second `Cache()` in one process is still `STORE_IN_USE` until close. `tick` and the sync methods go over the UDS and do not open the file. `Cache(...)` starts the daemon on first use and calls it over that socket for `tick`, `schedule_*`, and `sync_use_*`. It does not open `Cache<SqliteStore, FlockDrainLock, BdCli>`, and it does not call `load_repo_config`, `compose_tuned`, or `SqliteStore`. Contract §10 D4 carries the same sentence.

**REQ-BDC-0910.** Python calls the daemon over the UDS. `Cache(...)`, `tick`, `schedule_*`, and `sync_use_*` reach the daemon over that socket and do not open the cache file. It is not an in-process opener of the cache file and it does not need a local sc-runtime checkout. The public verb names stay. This phase does not publish the wheel.

**REQ-CLI-0001.** `sc-command` is crates.io 0.5.0. That replaces the git dependency at sc-runtime tag `v0.1.0`. The three-OS build and the one-line version envelope stay.

**ADR-CLI-0001.** The fold uses crates.io `sc-command` 0.5.0, not a git dependency on sc-runtime tag `v0.1.0`.

**ADR-API-0001.** Unchanged. `decode` is the only constructor. The socket carries the original request JSON. The CLI may decode locally for `USAGE`. The daemon calls `decode`. Do not POST an already-decoded `Request`.

**ADR-STORE-0005.** `SharedDb` / `sc-runtime-db-sqlite` replaces the `SqliteStore` dependency list. `CacheScheduleStore`'s `sc-cron` edge is dropped.

**ADR-SYNC-0006.** This sprint deletes Cargo feature `sc-cron-0-2` and declares registry `sc-cron` 0.5.0 on `crates/bd-cache-sync`. d-2 introduces that feature to keep local `sc-cron` 0.2.0 out of the daemon graph.

**ADR-PY-0003.** The UDS handle replaces `Cache<SqliteStore, FlockDrainLock, BdCli>`. One handle remains, and verbs on that handle still run one at a time.

**REQ-CRON status.** Registry `sc-cron` 0.5.0 keeps REQ-CRON-0015, REQ-CRON-0017, and REQ-CRON-0018 as amended. REQ-CRON-0013 and REQ-CRON-0014 stay as amended by d-2. The local-crate ids the registry scheduler does not keep, REQ-CRON-0001 through REQ-CRON-0012 and REQ-CRON-0016, are marked superseded in `docs/sc-cron/requirements.md`.

ADR-CLI-0002, ADR-CLI-0003, and ADR-CLI-0005 stay. `fake-bd`, the command table, and the cron-run signals are copied with the CLI. No `ADR-RUN-*` id is added.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | ADR-BDC-0017 | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal`, before the fold | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 2 | REQ-BDC-0801 | `bdc issues get` and `bdc cache status` against a d-2 daemon and fake `bd` (`NFR-BDC-0005`) | one JSON envelope, exit 0, `data` shaped as the contract | a second stdout document, or the widget example body |
| 3 | REQ-CLI-0007 | Unknown flag, and a typed cache error | exits 2 and 3 as contract §4, each with one envelope (`REQ-BDC-0802`) | exit 1, or text on stdout without `--format text` |
| 4 | ADR-BDC-0017 | A first-use start that fails, so the CLI never reaches the daemon on its endpoint | envelope code `DAEMON.NOT_RUNNING`, kind `unavailable`, retryable yes, exit 3. No database file created. No new §4 error row. The code is still emitted | exit 1, a new §4 error row, the code is omitted, or the CLI creates or opens a SQLite file |
| 5 | REQ-BDC-0801 | `bdc cache cron run --once` | the daemon runs one built-in sync (lease, drain, scopes, `bd-cache.run.v1`) and the CLI prints that reply | the CLI opens `sc_cron_schedule` or a second file |
| 6 | constrained_by REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | constrained_by evidence, not a second root: the command still runs with defaults. Identity comes from the metadata `FileSource`. The toml's absence is the optional `FileSource`. The acceptance root of REQ-BDC-0810 is d-2 criterion 9 | the CLI requires the toml, treats `config/default.json` as `bd-cache.toml`, or calls `sc_config::load` for either beads file |
| 7 | REQ-CLI-0012 | a CLI `get` with the daemon already up | the moved `crates/bd-cache-cli/tests/latency.rs` runs against a started daemon, transport seam only, and holds the NFR-BDC-0002 50 ms gate | a miss is "fixed" by linking the database into the CLI |
| 8 | ADR-BDC-0017 | After the fold, root workspace members | the public crates listed above are the members, `crates/bd-cache-daemon` exists, `app/` is gone, `crates/sc-cron` is gone, feature `sc-cron-0-2` is gone, rusqlite is 0.43, and `sc-cron` resolves to crates.io `0.5.0` | a second package named `sc-cron`, `app/` still present, the generated store still named `store-sqlite`, or rusqlite still 0.41 |
| 9 | the moved suites | After the fold, the moved test suites | `cargo test --workspace --exclude bd-cache-py --all-features` runs the moved suites of `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-daemon`, `sc-beads`, and `sc-bd-cli` | a moved suite is dropped, or a suite is replaced by a new table of checks |
| 10 | the sc-cron port | After feature `sc-cron-0-2` is gone, the same workspace test run | `cron_rows`, `cron_hurry`, `schedule_switch`, `compose`, and the Python-hook suite `hook_runner` still run, on `Cron<SharedDb>` | one of those suites is deleted, skipped, or still bound to `ScheduleStore` or `SqliteStore` |
| 11 | REQ-PY-0001 | A second `Cache()` in one process on the same file, before the first close | `STORE_IN_USE` until close. The daemon holds the database connection. The second call does not open the file | the second `Cache()` opens the file, or `STORE_IN_USE` is left to a later wheel |
| 12 | REQ-BDC-0910 | `Cache(...)`, `tick`, `schedule_*`, and `sync_use_*` | each reaches the daemon over the UDS and does not open the cache file | any of those opens the file, or a typed "daemon required" error replaces the verb |

The moved `crates/bd-cache-cli/tests/` suite is the proof before the fold. It calls the real daemon with fake `bd` (`NFR-BDC-0005`). It does not change `docs/bd-cache-cli/contract.md`. Run it before deleting `app/`. This table does not retire any current test. Criterion 9 is the same suites after the fold.

## Required validation

Before the fold, from the repository root:

```bash
cargo test --manifest-path app/Cargo.toml --locked
```

After the fold, the root workspace is the product. Run the phase-end command from `.claude/project/quality-policy.md`:

```bash
set -o pipefail
cargo fmt --all --check
cargo clippy --workspace --exclude bd-cache-py --all-targets --all-features -- -D warnings
cargo clippy --workspace --exclude bd-cache-py --lib -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --exclude bd-cache-py --no-deps
cargo test --workspace --exclude bd-cache-py --all-features
cargo build -p bd-cache-py
```

`cargo build -p bd-cache-py` is the fold check for that crate. This is not a wheel. `bd-cache-py` stays on `.github/workflows/python.yml`. This sprint does not publish the wheel.

## Dependencies

`must_follow` d-2. The artifact is the daemon's `SharedDb` with v3 schema applied, the explicit schedule migration, the daemon-linked `run_builtin` inside `app/crates/daemon/src/sync/` callable with `sc-cron-0-2` off, no `bd-cache-store` and no root `sc-cron` in the daemon graph, no path dependency on root `bd-cache-sync`, and the beads `FileSource` layers. The CLI acceptance runs that daemon. Moving the schema and the sync job into a contract sprint would lengthen the path.

Merge d-2 into this branch before every dev and fix round once d-2 is pushed. d-2's PR merges first. Do not wait for d-2 QA.

## Out of this sprint

A daemon-speaking Python wheel (0.1 verbs, 0.2 methods, `CacheError`), release channels, an sc-publish pin bump, MCP, a daemon that starts with no client, Monty conversion, and `PythonInvoker` work. `STORE_IN_USE` on a second `Cache()` in one process is acceptance criterion 11. `tick`, `schedule_*`, and `sync_use_*` over the UDS are acceptance criterion 12. `crates/bd-cache-py` keeps its name and path. Deliverable 6 is the UDS seam, and it is not a wheel. The public verbs stay, called over the UDS. They do not become a typed "daemon required" error. The crate must not open the daemon's file. `cargo build -p bd-cache-py` stays the gate. Under `crates/bd-cache-sync/**`, this sprint deletes feature `sc-cron-0-2`, moves the d-2 adaptations into the crate, and may edit `tests/**` and the gated modules to finish the port onto `Cron<SharedDb>`. Do not delete a current Python-hook test. Do not add a §4 error row to `docs/bd-cache-cli/contract.md`. The §10 changelog line in deliverable 1 stays. Do not create `docs/bd-cache-daemon/requirements.md`. The daemon crate's requirement trace is the existing repo ids named in ADR-BDC-0017, and that is the exception to the quality-policy per-crate requirements file.
