---
phase: d
status: planned
id: d-2
closure_type: integration
target_boundary: SharedDb v3 schema and the sync job
track: schema-sync
wave: 2
branch: sprint/d-2-schema-sync
worktree: sprint/d-2-schema-sync
recommended_agent: rust-developer
recommended_model: opus
vertical_rationale: >
  The current store body and its tests move onto the scaffold SharedDb in
  one commit, and schedule rows move onto the scaffold table
  sc_cron_schedules. The v3 DDL does not change. The 0.5.0-facing sync
  modules are built inside app/ in this sprint, so the daemon's package
  graph contains registry sc-cron 0.5.0 and not local sc-cron 0.2.0.
  A separate sync sprint would lengthen d-1 → d-2 → d-3. Width stays 1.
must_follow:
  - d-1
parallel_safe: []
requirements:
  owns: []
  constrained_by:
    - REQ-BDC-0001
    - REQ-BDC-0006
    - REQ-BDC-0101
    - REQ-BDC-0103
    - REQ-BDC-0104
    - REQ-BDC-0107
    - REQ-BDC-0720
    - REQ-BDC-0722
    - REQ-BDC-0723
    - REQ-BDC-0724
    - REQ-BDC-0727
    - REQ-BDC-0810
    - NFR-BDC-0005
    - NFR-BDC-0007
    - REQ-STORE-0001
    - REQ-STORE-0002
    - REQ-STORE-0003
    - REQ-STORE-0005
    - REQ-CRON-0013
    - REQ-CRON-0014
    - REQ-CRON-0015
    - REQ-CRON-0017
    - REQ-CRON-0018
    - REQ-BDC-0102
    - REQ-BDC-0725
    - REQ-BDC-0729
    - REQ-BDC-0730
    - NFR-BDC-0001
    - NFR-BDC-0004
    - REQ-STORE-0004
    - REQ-STORE-0006
    - REQ-STORE-0007
    - REQ-STORE-0008
    - REQ-MODEL-0001
    - REQ-MODEL-0002
    - REQ-MODEL-0003
    - REQ-MODEL-0004
    - REQ-MODEL-0005
    - REQ-SYNC-0001
    - REQ-SYNC-0004
    - REQ-SYNC-0005
    - REQ-SYNC-0010
    - REQ-SYNC-0012
    - REQ-SYNC-0013
adrs:
  - ADR-STORE-0001
  - ADR-STORE-0002
  - ADR-STORE-0003
  - ADR-STORE-0004
  - ADR-STORE-0005
  - ADR-STORE-0006
  - ADR-BDC-0006
  - ADR-BDC-0011
  - ADR-BDC-0014
  - ADR-BDC-0017
  - ADR-SYNC-0002
  - ADR-SYNC-0006
  - ADR-SYNC-0008
  - ADR-CRON-0006
  - ADR-CRON-0008
  - ADR-CRON-0009
owned_paths:
  - "app/crates/schema/**"
  - "app/crates/store-sqlite/**"
  - "app/crates/daemon/Cargo.toml"
  - "app/crates/daemon/src/lib.rs"
  - "app/crates/daemon/src/cron.rs"
  - "app/crates/daemon/src/sync/**"
  - "app/crates/daemon/src/sync_job.rs"
  - "app/crates/daemon/src/beads_files.rs"
  - "Cargo.toml"
  - "Cargo.lock"
  - "crates/bd-cache-cli/Cargo.toml"
  - "crates/bd-cache-py/Cargo.toml"
  - "app/Cargo.toml"
  - "app/Cargo.lock"
  - "app/crates/daemon/tests/**"
  - "docs/architecture.md"
  - "docs/bd-cache-store/architecture.md"
  - "docs/bd-cache-sync/architecture.md"
  - "docs/requirements.md"
  - "docs/bd-cache-store/requirements.md"
  - "docs/sc-cron/requirements.md"
  - "docs/bd-cache-sync/requirements.md"
  - "crates/bd-cache-sync/**"
  - "crates/bd-cache-model/**"
paths_to_delete: []
---

# Sprint d-2 — BD-CACHE schema and the sync cron job

## Binding owner instruction

Binding owner instruction: [intent.md](intent.md). Copy sources for this sprint are in Deliverables. Sprint count, width, schema, and `user_version` stay as intent and the phase wave table state them.

## Outcome

The daemon's one `SharedDb` holds the current BD-CACHE file. V3 DDL and the extension tables stay byte for byte. `user_version` stays 3. Cron is the scaffold's: registry `sc-cron` 0.5.0 `Cron<SharedDb>` and `NewSchedule` on `sc_cron_schedules`. The cron-parser seam is registry `sc-cron` 0.5.0 `CronExpr::parse`. Five-field input is rejected. Do not normalize a five-field expression by prepending a field. The 0.5.0-facing copies of the sync modules are built only inside `app/crates/daemon/src/sync/` during this sprint. Root `crates/bd-cache-sync/Cargo.toml` keeps its path dependency on local `sc-cron` 0.2.0 and does not declare registry `sc-cron` 0.5.0. Do not keep the local `sc-cron` 0.2.0 table shape or a second scheduler. An explicit migration moves existing `sc_cron_schedule` rows onto `sc_cron_schedules` in the same file. When migration sees a five-field expr it fails `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`, and changes nothing (`user_version` stays, `sc_cron_schedule` stays). That is not `BD_CACHE.SCHEMA_VERSION`: `user_version` is already 3. Ordinary open of a file that still has `sc_cron_schedule` fails with the same code, for the same reason. Recovery is acceptance criterion 12: `schedule set` replaces the stored expression, then migration is re-run, and ordinary reads stay failed until migration succeeds. `schedule set` on that file replaces the expression in `sc_cron_schedule` with a six- or seven-field expression, and the user re-runs migration. Do not silently rewrite five fields to six. That is not a new cache schema. The built-in sync run is Rust: the daemon-linked `run_builtin` inside `app/crates/daemon/src/sync/`, copied from `bd_cache_sync::run_builtin` and adapted with `hook`, through `sc-beads` and `sc-bd-cli`. That copy is not claimed to be free of the 0.2.0 process API until the adaptation lands. Do not add Monty conversion, `PythonInvoker` work, or a Monty-over-Python hook redesign. Leave the scaffold `MontyInvoker` registration, and do not build product behavior on it. Current Python-hook tests stay with the ported code. The current store body and every current store test move onto this open. `SqliteStore` is not what the daemon links. Repository config and `metadata.json` are read with sc-config `FileSource` layers. Copy sources are named in Deliverables.

`docs/architecture.md` means the `ADR-BDC-0014` section and the crate-layout rows that name the database owner. Record that the live schedule table is now the scaffold `sc_cron_schedules` on `SharedDb`, and that `user_version` stays 3. Cite ADR-BDC-0017 for the opener, WAL, the reader pool, the macOS Unix socket, who starts the daemon, and `DAEMON.NOT_RUNNING`. Do not restate that ADR's provenance, and do not rewrite unrelated ADRs. The related ADR edits are the ADR-SYNC-0002 stay sentence and the ADR-SYNC-0006 feature sentence in Planned amendments. d-3 later adds the `bd-cache-daemon` row to the same file and names the crate-level decision in `docs/bd-cache-daemon/architecture.md`. `docs/bd-cache-store/architecture.md` gets the same migration note. `format_golden.rs` and `tests/fixtures/v3-schema.sql` move with the store tests. `format_golden.rs` is the schema seam for the REQ-STORE-0003 amendment: golden assertions that the live schedule table is `sc_cron_schedule` change to `sc_cron_schedules` and are not required to stay unchanged. The unmigrated schedule fixture is not that golden: it is a v2 `sc_cron_schedule` file produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs`.

`Cargo.toml`, `Cargo.lock`, `crates/bd-cache-cli/Cargo.toml`, `crates/bd-cache-py/Cargo.toml`, `app/Cargo.toml`, and `app/Cargo.lock` are manifest-only edits in this sprint: feature lines and dependency lines. No product Rust in those six files. `crates/bd-cache-model/**` is edited here only when `SchemaPackageRef` must accept sc-config's JSON value.

## Contract this sprint implements

The schedule table is the statement already in `designed/crates/daemon/src/cron.rs`. d-1 leaves that statement in place. This sprint keeps it and adds the v3 statements beside it:

```sql
CREATE TABLE IF NOT EXISTS sc_cron_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    body TEXT NOT NULL
);
```

`body` is the JSON `sc_cron::Schedule` that `Cron<SharedDb>` reads back. Build a migrated row with `NewSchedule` (`name`, `cron` from the stored `expr`, `job`, `input` from the stored payload), the same struct `cron.add` takes. Do not invent a second JSON schema.

The source table is `sc_cron_schedule` as `crates/bd-cache-store/src/schema.rs` creates it (`name`, `expr`, `enabled`, `payload`, and the other version-2 columns) with `meta` key `sc_cron_schedule_version` = 2.

Beads files, after `sc-config` feature `toml` is enabled on the daemon:

```rust
let toml_layers = Layers::new().push(
    FileSource::new(repo.join(".beads/bd-cache.toml")).optional(),
);
let meta_layers = Layers::new().push(FileSource::new(beads_dir.join("metadata.json")));
```

`sc_config::load` is not called for either file. A missing toml contributes nothing. `metadata.json` is required for `dolt_database` and `project_id`. Strip a top-level `bd` key before `RepoConfig` sees the value. `FileSource::accepts` does not ignore one named key.

## Deliverables

Copy sources are named on the items below. This sprint does not copy `crates/bd-cache-cli`.

1. Copy `crates/bd-cache-store` (`src/schema.rs` (`V3_SCHEMA` and the extension tables), the store behavior, and `tests/` including `format_golden.rs` and `tests/fixtures/`) onto the scaffold store role (`REQ-BDC-0107`, `ADR-STORE-0001`, `ADR-STORE-0006`). `store-sqlite` applies the existing SQL with `SharedDb::apply_schema` on the writer thread. There is no second connection and no `ensure_column` helper. Do not put the `widgets` table back. Do not rewrite the v3 DDL or the extension tables. Bring every current test under `crates/bd-cache-store/tests/` with that body, including `format_golden.rs` and `tests/fixtures/v3-schema.sql`. Edit a test only so it follows who opens the file. The assertions stay, except the schema seam in `format_golden.rs` (REQ-STORE-0003): assertions that the live schedule table is `sc_cron_schedule` change to `sc_cron_schedules` and are not required to stay unchanged. Do not add a replacement golden. `crates/bd-cache-store/tests/drain_lock.rs` follows the single `SharedDb` seam (REQ-STORE-0005): two processes still contend for `FlockDrainLock` on the cache file that seam opens, and the assertions stay (one holder, the sibling `.drain.lock` path). `crates/bd-cache-store/tests/two_process_ingest.rs` follows that same seam: the parent's handle is the one `SharedDb` writer connection, the child ingests the same file, and the assertions stay (the parent reads the child's ingest). The seam move is the opener (`SharedDb`, not `SqliteStore`).
2. The cache SQL on a new file is the current text:
   - v3 DDL, byte for byte from `V3_SCHEMA` in `crates/bd-cache-store/src/schema.rs`.
   - Extension tables `scope`, `scope_member`, `ready_base`, `ready_base_blocked`, `tick_lease`, `hook_state`, `sync_run`, and the nullable columns already listed in that file (`ADR-STORE-0001`, `ADR-STORE-0006`).
   - `sc_cron_schedules` as the statement above.
   - No `widgets` table and no `sc_cron_schedule` table.
   - `PRAGMA user_version` is set to 3 only when the file's version is 0. Version 3 is opened. Any other nonzero version fails `BD_CACHE.SCHEMA_VERSION` and is left unchanged (`REQ-BDC-0103`). A file already at `user_version` 3 that still has `sc_cron_schedule` is criterion 4 (`BD_CACHE.SCHEDULE_INVALID`), not `SCHEMA_VERSION`.
3. Identity and repository settings move to sc-config (`REQ-BDC-0101`, `REQ-STORE-0001`, `REQ-BDC-0104`, `REQ-BDC-0810`). Copy source: `crates/bd-cache-store/src/location.rs` and `crates/bd-cache-store/tests/location.rs`. The beads `FileSource` loader lives in `app/crates/daemon/src/beads_files.rs`. Do not keep `load_repo_config` as the reader, and do not add a config crate. `beads_dir` stays as the name of the path rule. This is the daemon `FileSource` root of REQ-BDC-0810. d-3 criterion 6 is constrained_by evidence for that id, not a second root.
   - `sc_config::load` cannot do this. At `v0.5.0` it takes an `AppName` and reads only `./config` (`default.json` required, `local.json` optional, then the env prefix). `Loader` is `pub(crate)`. The contract still says bdc does not call `sc_config::load` for the beads file. That sentence stays true.
   - Enable sc-config feature `toml` (it is not a default feature). Load `<repo>/.beads/bd-cache.toml` with the `Layers` and `FileSource` sample above. A missing file contributes nothing and the defaults apply.
   - Load `metadata.json` with the second sample. The directory is `$BEADS_DIR` when that is set, otherwise `<repo>/.beads/`. The file supplies `dolt_database` and `project_id`. Extra JSON keys from bd are ignored by the identity type.
   - First open records those two fields into `meta`. A later open with a different `project_id` is `BD_CACHE.WRONG_DATABASE` (`REQ-BDC-0104`).
   - Drop a top-level `bd` key with a warning before `RepoConfig` sees the value (`REQ-BDC-0810`). The strip is that one step, not a second parser.
   - `BEADS_DIR`, the default path `.bd-cache/<dolt_database>.bd-cache.sqlite3`, and the portable-name checks stay application code on the loaded values, copied from `location.rs`. `schema_packages` stays opaque. If `SchemaPackageRef(toml::Value)` in `crates/bd-cache-model/src/config.rs` will not deserialize from sc-config's JSON value, change that newtype. That is the only edit under `crates/bd-cache-model/**`. Do not add a parser crate.
4. Migration command, executed only by the daemon on the open file (`ADR-BDC-0014`, `REQ-BDC-0720`). Copy sources: `crates/bd-cache-store/src/schedule.rs` (the v2 `sc_cron_schedule` writer) and `crates/bd-cache-sync/src/{cron,schedule}.rs` (the row operations, adapted onto `NewSchedule`).
   - Read `sc_cron_schedule` and `meta.sc_cron_schedule_version`. Version 2 is the known source. The unmigrated fixture is a v2 `sc_cron_schedule` file produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs`, not by `tests/fixtures/v3-schema.sql`.
   - Insert `sc_cron_schedules` rows named `bd-cache.sync.builtin` and `bd-cache.sync.python` when those source rows exist. Keep those stored names. `body` is a phase-h `Schedule` built with `NewSchedule`. `expr` must parse as registry `sc-cron` 0.5.0 `CronExpr::parse`. Five-field input is rejected as `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`. Do not normalize a five-field expression by prepending a field, and do not silently rewrite five fields to six. When migration sees a five-field expr it changes nothing (`user_version` stays, `sc_cron_schedule` stays), and the error names each offending row and its expression. That error is not `BD_CACHE.SCHEMA_VERSION`: the file's `user_version` is already 3. Any other rejected expression aborts the same way and leaves the file unchanged. Recovery is acceptance criterion 12.
   - `schedule set` on that not-yet-migrated file updates the expression in `sc_cron_schedule`, so the new binary can replace a stored five-field expression with a six- or seven-field expression. The user re-runs migration. Ordinary cache reads still fail until migration succeeds. This repair does not migrate the file and does not rewrite five fields to six by itself.
   - Ordinary open does not run this migration. A file whose `user_version` is already 3 and that still has `sc_cron_schedule` as its schedule store fails `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`, until the command runs (`REQ-BDC-0103`, `REQ-STORE-0002`, `REQ-BDC-0001`). The same code is used because this is not a schema-version refusal: `user_version` is already 3, so `BD_CACHE.SCHEMA_VERSION` does not apply. The exception is that `schedule set` repair: it writes the new expression into `sc_cron_schedule` and does not migrate the file. Ordinary reads stay failed until migration succeeds.
   - After migration, exactly one of the two rows is enabled when the source had one enabled row, and zero enabled rows stay zero (`REQ-BDC-0720`). Keep the stored names. Do not retarget a row at Monty, and do not add `PythonInvoker` work. Do not add a second consumer row.
   - Stop serving `sc_cron_schedule` in the same transaction (drop it, or leave it and never read it). Do not keep two live schedule stores.
   - Do not create another file.
5. Copy-then-adapt the `bd-cache-sync` modules the daemon links onto registry `sc-cron` 0.5.0 `Cron<SharedDb>` and `NewSchedule`, and compile those adapted copies only inside `app/crates/daemon/src/sync/`. Source files: `crates/bd-cache-sync/src/{run,lease,schedule,control,cron,job,python_job,hook,payload,history,text,trust,mode_lock,compose,front_end}.rs` and `crates/bd-cache-sync/src/health.rs`. Today `run_builtin` and `TickLease` are behind feature `testing`, and the root crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. The daemon's graph drops `bd-cache-store` and root `sc-cron` 0.2.0. Registry `sc-cron` is 0.5.0, already the app workspace's dependency. Do not put root `sc-cron` 0.2.0 into the app workspace, and do not add it as a path dependency of the daemon. Do not path-depend the daemon on root `bd-cache-sync` in this sprint: that crate depends on local `sc-cron` 0.2.0, and a path dependency would put local 0.2.0 and registry 0.5.0 in the same Cargo package graph.

   One mechanism keeps the two versions apart. The 0.5.0-facing sync modules are built only inside `app/` during d-2. They are not declared as a registry dependency of root `crates/bd-cache-sync/Cargo.toml`. That file's `sc-cron` dependency stays the workspace path, local 0.2.0, until d-3 deletes local `crates/sc-cron` and only then adds registry `sc-cron` 0.5.0. The app workspace and the root workspace are two package graphs and two lockfiles. Root `Cargo.lock` contains local `sc-cron` 0.2.0 and does not contain registry `sc-cron` 0.5.0. `app/Cargo.lock` contains registry `sc-cron` 0.5.0 and does not contain local `sc-cron` 0.2.0. Do not add a CI workflow for this check.

   Modules that still need the 0.2.0 API during d-2 sit behind the non-default feature `sc-cron-0-2` in the root crate. Only the root workspace builds that feature: `bd-cache-cli` and `bd-cache-py` depend on `bd-cache-sync` with `sc-cron-0-2`, and this crate's dev-dependency on itself enables it so the root test build still compiles those callers. Those feature lines are the manifest-only edits of `crates/bd-cache-cli/Cargo.toml` and `crates/bd-cache-py/Cargo.toml`. The app daemon does not enable `sc-cron-0-2` and does not compile the root crate. d-3 deletes `sc-cron-0-2` when it deletes local `crates/sc-cron`. d-3 may edit `crates/bd-cache-sync/tests/**` and the modules that were gated by that feature to finish their port onto `Cron<SharedDb>`. That is not a deletion-only edit.

   Every module and every test that sits behind `sc-cron-0-2` has one end state and one owner. The owner is the sprint that makes the end state true. d-2 owns the 0.5.0-facing copy inside `app/crates/daemon/src/sync/`. d-3 owns the root test port and the deletion of the gated root copy. d-2 does not delete a test. A later test under `crates/bd-cache-sync/tests/` that still names a 0.2.0 type and is not in this table (`health`, `e2e`, `live`, `cron_logging`, `schedule_logging`, `drain_bd_cli`, `perf`) is ported by that same d-3 seam move. None of those files are deleted.

   | Module | Source | 0.2.0 symbols | End state | Owner |
   |---|---|---|---|---|
   | compose | `src/compose.rs` | `CacheScheduleStore` opened through `compose`, `compose_with`, `compose_with_config`, `compose_with_config_and_backend`, `compose_tuned` | After d-3, `bd_cache_sync::compose*` is removed. It is not kept as the client. The CLI sends the original request JSON over the UDS. The daemon calls `decode`. The CLI does not POST an already-decoded `Request`. `bd-cache-py`'s `compose.rs`, `handle.rs`, and `phase_b.rs` call the daemon over that socket and do not call `compose_tuned`. The root file stays behind `sc-cron-0-2` until that removal. Not in the daemon graph. | d-3 |
   | schedule | `src/schedule.rs` | `ScheduleStore`, `Schedule`, `Scheduler`, `CronError`, `Clock`, `JitterSource`, `MissedTickPolicy`, `RunOutcome`, `ScheduleSpec`, `ScheduleName`, `Timestamp`, `ScheduleId`, `Generation` | Copy-then-adapt `set\|show\|enable\|disable\|clear` and `use-python\|use-builtin` onto `NewSchedule` and `sc_cron_schedules` through `Cron<SharedDb>` inside `app/crates/daemon/src/sync/`. The cron-parser seam is registry `sc-cron` 0.5.0 `CronExpr::parse`. `schedule set` and `sync use-python --cron` reject a five-field expression as `BD_CACHE.SCHEDULE_INVALID` on field `cron`. Six-field, seven-field, and `@macro` expressions follow that parse. Do not normalize a five-field input by prepending a field. The help string and the five-field test-file edits are d-3 deliverable 1. d-2 does not edit those files. The root `ScheduleStore` callers stay behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | cron | `src/cron.rs` | `ScheduleStore`, `Clock`, `JitterSource`, `RunOutcome` | Copy-then-adapt `cron_run_once` and `cron_run_hurried` onto `Cron<SharedDb>` inside `app/`. The root 0.2.0 worker path stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | job | `src/job.rs` | `Job`, `TargetResolver`, `HookTarget`, `Clock`, `CronError`, `RunOutcome`, `StopDecision`, `Schedule` | Copy-then-adapt `BuiltinSyncJob` and the resolver arm that builds the Python row's job onto `sc_invoke::Job` (`kind`, `spec`, `timeout`) stored in `NewSchedule.job` and run by `Cron<SharedDb>`. The Python arm uses the adapted `python_job` Rust spawn. The root `TargetResolver` stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | python_job | `src/python_job.rs` | `PythonHook`, `Job`, `HookCall`, `HookEvent`, `HookOutput`, `HookStatus`, `RunOutcome`, `StopDecision`, `Clock` | Copy-then-adapt onto the daemon-linked 0.5.0 `sc_invoke::Job` in d-2. The spawn is Rust, copied from this file's process launch. No Monty. No new `PythonInvoker` product work. Do not register `sc_invoke::PythonInvoker`. Do not retarget the row at `MontyInvoker`. The stored name `bd-cache.sync.python` stays. The root 0.2.0 `PythonHook` / `Job` impl stays behind `sc-cron-0-2` until d-3 replaces it with this adaptation. | d-2 |
   | hook | `src/hook.rs` | `sc_cron::process::{ChildSpec, TempCwd, supervise}`, `sc_cron::process::Captured` | Copy-then-adapt onto a Rust spawn inside `app/crates/daemon/src/sync/` (tree kill, capped pipes, the `bd-cache.run.v1` request). 0.5.0 does not export `process::supervise`. Not `MontyInvoker` and not `PythonInvoker`. The root file stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | payload | `src/payload.rs` | `PythonHook`, `RunTimeout`, `ScheduleName`, `is_identifier`, `sc_cron::process::{ChildEnv, ChildSpec, TempCwd, supervise}` | Copy-then-adapt the payload decoder onto Rust checks (`is_identifier` stays application code; the row name is `NewSchedule.name`, not `ScheduleName`). The interpreter check uses the same Rust spawn as `hook` and `python_job`. No `PythonHook`. No `PythonInvoker`. The root file stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | history | `src/history.rs` | `Schedule`, `ScheduleSpec`, `Timestamp`, `ScheduleId`, `Generation` | Copy-then-adapt `RowHistory::of` onto 0.5.0 `Schedule` (`id`, `name`, `last_run_at`, `last_error`) and `ScheduleId`. `Timestamp` becomes 0.5.0's `chrono` timestamp. `ScheduleSpec` and `Generation` have no 0.5.0 counterpart; the read uses `Schedule.last_run_at`. The root file stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | text | `src/text.rs` | none (`Redactor`, `cut`, `MAX_KEPT_STDERR_BYTES`; no `sc_cron` import) | Copy the Rust redaction next to the adapted `hook`. It is not gated on `sc-cron-0-2` in the daemon copy. The root file may stay compiled with the gated callers until d-3. | d-2 |
   | trust | `src/trust.rs` | none (`TrustedCacheFile`, `Untrusted`; no `sc_cron` import) | Copy the Rust trust check next to the adapted `hook` and `python_job`. It is not gated on `sc-cron-0-2` in the daemon copy. The root file may stay compiled with the gated callers until d-3. | d-2 |
   | control | `src/control.rs` | none (`StopFlag`, `Budget`) | Copy into `app/crates/daemon/src/sync/`. The daemon's route closes over this `StopFlag`. | d-2 |
   | mode_lock | `src/mode_lock.rs` | none (file lock) | Copy into `app/crates/daemon/src/sync/`. | d-2 |
   | front_end | `src/front_end.rs` | `ScheduleStore`, `Clock`, `JitterSource` | Copy-then-adapt `execute` onto `Schedules` over `Cron<SharedDb>`. `execute` already returns `ApiError`. d-3's route calls `execute` for front-end verbs other than `Request::CronRun`. `Request::CronRun` does not call `execute`. The root `ScheduleStore` bound stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | run | `src/run.rs` | `run_builtin` calls `hook` (`sc_cron::process::{ChildSpec, TempCwd, supervise}`, `Captured`) and `TrustedCacheFile`. It is not free of sc-cron 0.2.0. It does not name `ScheduleStore`. | Copy-then-adapt with `hook` into `app/crates/daemon/src/sync/`. The daemon-linked `run_builtin` is what `sync_job.rs` registers. The root file stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | lease | `src/lease.rs` | `run_id_on`'s `sc_cron::Clock` | `TickLease` is copied into `app/` and is what the daemon-linked run calls. `run_id_on`'s 0.2.0 `Clock` bound is not what that run calls; it stays on the root copy behind `sc-cron-0-2` until d-3 deletes it. | d-2 |
   | health | `src/health.rs` | `Schedule`, `ScheduleStore`, `Timestamp` | Copy-then-adapt `execute_api` and `sync_facts` so the daemon read uses `sc_cron_schedules` through `Cron<SharedDb>`. `execute_api` already returns `ApiError`. `sync_facts` returns `SyncFacts`. The root `ScheduleStore` read stays behind `sc-cron-0-2` until d-3 deletes that copy. | d-2 |
   | cron_rows | `tests/cron_rows.rs` | `ScheduleStore`, `ManualClock` | Ported onto `Cron<SharedDb>` as a seam move. Not deleted. Assertions stay. Still runs after `sc-cron-0-2` is gone. d-2 does not delete the file. d-3 may edit it to finish the port. | d-3 |
   | cron_hurry | `tests/cron_hurry.rs` | 0.2.0 worker stop (`ScheduleStore`) | Ported onto `Cron<SharedDb>` as a seam move. Not deleted. Assertions stay. Still runs after the feature is gone. d-2 does not delete the file. d-3 may edit it to finish the port. | d-3 |
   | schedule_switch | `tests/schedule_switch.rs` | 0.2.0 `sc_cron_schedule`, `PythonHook` protocol `sc-cron.hook.v1` | Ported onto `Cron<SharedDb>` as a seam move. Not deleted. Assertions stay, including the enabled-row rule (acceptance criterion 5). Still runs after the feature is gone. d-2 does not delete the file. d-3 may edit it to finish the port. | d-3 |
   | job_threading | `tests/job_threading.rs` | none (`join_idle` on the cache mutex) | Copied onto the daemon-linked cache mutex. Assertions stay. Not deleted. | d-2 |
   | compose | `tests/compose.rs` | `compose`, `SqliteStore` | Ported onto `Cron<SharedDb>` as a seam move. Not deleted. Assertions stay. Still runs after the feature is gone. It does not keep calling `compose_tuned` or opening `SqliteStore`. d-2 does not delete the file. d-3 may edit it to finish the port. | d-3 |
   | builtin_run | `tests/builtin_run.rs` | `run_builtin`, which calls `hook`'s 0.2.0 `supervise` | Ported onto the daemon-linked `run_builtin` over `Cron<SharedDb>`. Not deleted. Assertions stay (lease, drain, scopes, hook). | d-2 |
   | hook_runner | `tests/hook_runner.rs` | post-sync hook through `sc_cron::process::supervise` and `Captured` (the Python-hook tests) | Ported onto `Cron<SharedDb>` as a seam move. Not deleted. Assertions stay. Still runs after the feature is gone. d-2 does not delete the file. d-3 may edit it to finish the port. | d-3 |
6. After that edit, `app/crates/daemon/src/sync_job.rs` registers the Rust built-in run and the Python row's adapted job on the daemon's `Cron<SharedDb>` (`REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0727`, `REQ-BDC-0006`). The built-in row calls the daemon-linked `run_builtin` in `app/crates/daemon/src/sync/`: `TickLease`, drain, every scope, the current post-sync hook behavior that already ships, then the reply. The Python row's `sc_invoke::Job` is the d-2 adaptation of `python_job` (Rust spawn). Leave the scaffold `MontyInvoker` registration in `cron.rs`. Do not build product behavior on it. Do not add `PythonInvoker` work. Do not delete a current Python-hook test. Backend calls go through `sc-bd-cli` (`REQ-BDC-0006`). The daemon path-depends on `bd-cache`, `bd-cache-model`, `sc-beads`, and `sc-bd-cli`. It does not path-depend on root `bd-cache-sync`, `bd-cache-store`, or the root `sc-cron`. Those dependency lines are the manifest-only edits of `app/Cargo.toml` and `app/crates/daemon/Cargo.toml`, with `app/Cargo.lock` updated to match. Wire that registration from `cron.rs` and `lib.rs`. Those two files, and `app/crates/daemon/Cargo.toml`, are the d-1 paths this sprint also edits. Leave `app/boundaries/**` as d-1 copied them. d-3 deletes `app/`. New daemon tests of the migration, the `FileSource` loader, and this registration live under `app/crates/daemon/tests/**`.
7. The store operations the sync needs implement `CacheStore` and `DrainLock` over this `SharedDb` (`REQ-STORE-0005`). Copy sources: `crates/bd-cache-store/src/{store,lock,registry,codec}.rs`. The database runs in WAL. The daemon serves reads from `SharedDb`'s reader pool: one writer connection and several readers, so reads run in parallel and do not wait behind writes or sync ticks. `NFR-BDC-0007` is reworded to one writer connection by req-author, with judge-jev approval. The Planned amendments section is the in-place text. This planning pass does not edit the requirements file. The 5 s busy timeout still applies (`REQ-BDC-0103`). `FlockDrainLock` stays the name of the flock `DrainLock`. `SqliteStore` and `CacheScheduleStore` do not stay as the daemon's openers.

## Planned amendments

This sprint applies these in-place amendments. No new ids. This planning pass does not edit the requirements files.

**REQ-CRON-0015.** Five-field input is rejected. Six-field, seven-field, and `@macro` expressions follow registry `sc-cron` 0.5.0 `CronExpr::parse`. Do not normalize a five-field input by prepending a field. d-3 is constrained by this same text.

**REQ-STORE-0003.** The live schedule extension is `sc_cron_schedules`. v3 DDL stays byte for byte and `user_version` stays 3. `format_golden.rs` is the schema seam: its assertions that the live schedule table is `sc_cron_schedule` change to `sc_cron_schedules`. Those current golden assertions are not required to stay unchanged.

**REQ-BDC-0103, REQ-STORE-0002, and REQ-BDC-0001.** A file whose `user_version` is already 3 and that still has `sc_cron_schedule` fails ordinary open with `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`. That is not `BD_CACHE.SCHEMA_VERSION`, because `user_version` is already 3. `schedule set` can replace the stored expression. Ordinary reads stay failed until migration succeeds. A file whose `user_version` is another nonzero value is still `BD_CACHE.SCHEMA_VERSION` and is left unchanged. Version 0 is initialized to 3. Criteria 4 and 12 keep that order: ordinary reads do not succeed before migration.

One `SharedDb` open is one writer connection plus the reader pool. A second store open of that file is still refused, including through a symlink that resolves to it. Acceptance evidence replaces `one_connection_per_process` and `one_connection_per_process_through_a_symlink` with evidence that a second open is refused and that reads use the pool. A refused file is left unchanged: the version, identity, and journal-mode checks run before WAL is set.

**REQ-STORE-0004.** The refused one-connection claim is that second store open. One `SharedDb` open still has the writer connection and the reader pool. The `CacheStore` rules otherwise stay.

**REQ-STORE-0007.** `load_repo_config` is not the reader. The daemon reads `.beads/bd-cache.toml` and `metadata.json` with `FileSource` layers. d-3's dependents stop calling `load_repo_config`.

**REQ-CRON-0014.** `enabled` lives on the schedule body / `NewSchedule`, not as a SQL column on `sc_cron_schedules`. `set_enabled` still flips that flag.

**REQ-CRON-0013.** The Python sync row's runner is the daemon's Rust spawn. Events, stdin JSON, the stop answer, and tree kill stay. There is no `PythonHook` type on the 0.5.0 payload.

**REQ-BDC-0725.** The Python sync row still replaces the built-in sync. Its runner is that same daemon Rust spawn. The events, the stdin JSON, and the stop answer stay. The harness does not open the cache file. No `PythonHook` type on the 0.5.0 payload.

**REQ-BDC-0729.** `BD_CACHE.SCHEDULE_INVALID` stays kind `invalid_input`, exit 3. Raised by `schedule set|enable`, `sync use-python`, ordinary open of a `user_version` 3 file that still has `sc_cron_schedule`, and the migration command. The same code, the same kind, and the same exit. `details.field` and `details.reason` stay. This is not a new contract §4 row. The existing §4 row's raised-by cell names those callers.

**REQ-SYNC-0001.** The built-in run stays the library `run_builtin` adaptation. The daemon's `Cron<SharedDb>` calls that copy. Local `sc-cron` 0.2.0 `SyncJob` is not the driver.

**REQ-SYNC-0005.** The binding sentence stays. The reader pool does not replace `Arc<Mutex<Cache>>` or `spawn_blocking`.

**REQ-SYNC-0010.** The end-to-end flow still runs the built-in drain through the real cache and `BdCli` (fake `bd` in CI). The opener is the daemon's `SharedDb`, not `SqliteStore`. The scheduler is `Cron<SharedDb>`. After d-3, `compose*` is not the client.

**REQ-BDC-0720.** The sync rows are `NewSchedule` values on `sc_cron_schedules`, read and written through `Cron<SharedDb>`. At most one built-in row and one Python row, and at most one of them enabled. The stored names stay `bd-cache.sync.builtin` and `bd-cache.sync.python`. The built-in run is the Rust `run_builtin` adaptation.

**REQ-BDC-0723.** Hook isolation stays: private cwd, cleared environment except the allowlist, capped pipes, tree kill, and the trust check before launch. The runner is the daemon's Rust spawn. Registry `sc-cron` 0.5.0 does not export `process::supervise`.

**REQ-BDC-0724.** `sync use-python` still writes one Python row and leaves at most one row enabled, through `NewSchedule` on `Cron<SharedDb>`. The Python arm is the Rust spawn adapted from `python_job`. No `PythonInvoker`. The row is not retargeted at `MontyInvoker`.

**NFR-BDC-0007.** One writer connection. The wording is the req-author amendment approved by judge-jev: the daemon's `SharedDb` has one writer connection; reads come from that `SharedDb`'s reader pool and do not wait behind writes or sync ticks; the file runs in WAL; schedule rows live on that same `SharedDb`, not on a second database file.

**ADR-SYNC-0002.** The reader pool does not change the `Arc<Mutex<Cache>>` / `spawn_blocking` decision. The copied decision stays.

**ADR-SYNC-0006.** Cargo feature `sc-cron-0-2` is d-2-only. It keeps local `sc-cron` 0.2.0 out of the daemon graph. d-3 deletes that feature and declares registry `sc-cron` 0.5.0 on `crates/bd-cache-sync`.

**REQ-CRON-0007.** The live table `sc_cron_schedules` is `id`, `name`, and `body`. It has no generation column. v3 DDL and `user_version` stay 3. Do not add a generation column. These `crates/bd-cache-store/tests/schedule_store.rs` assertions are retired and are not ported onto the SharedDb seam, because a stale generation cannot fence a write that has nothing to compare:

- `a_stale_generation_is_fenced_on_every_run_state_write`
- `replace_of_an_active_row_keeps_its_id_raises_its_generation_and_keeps_the_flag`
- the generation checks in `create_reads_back_every_field_and_keeps_timestamps_as_given`, `create_after_stop_restarts_in_place_with_every_field_from_the_new_row`, `run_state_writes_on_an_ended_row_change_nothing`, and `set_enabled_flips_only_the_flag_and_set_next_is_refused_while_disabled` (`record_run`, `set_next`, `stop`, and `disable` take a `Generation`)

`a_corrupt_row_is_named_by_get_and_skipped_by_list_active` and `list_active_survives_reopen_and_orders_by_created_at` are ported onto this table without a schema change. A `body` that does not decode is named by `get` of that id and is not served as a schedule; the good row stays readable by its id. A full list fails rather than skipping, because the scaffold select decodes every row. Reopen reads the same rows back in `Cron::list` order (name, then id). There is no `created_at` column to order by.

**REQ-CRON-0017.** One enabled row is still one transaction. The live API is `Cron<SharedDb>` and `NewSchedule`. At most one of the two sync rows is enabled, and a write that would enable both does not.

**REQ-CRON-0018.** Hook isolation stays. The Phase D runner is the daemon's Rust spawn (tree kill, capped pipes). Registry `sc-cron` 0.5.0 does not export `process::supervise`.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | REQ-STORE-0003 | Open a new temp file | `user_version` is 3; `sqlite_master` has the v3 tables, the extension tables, and `sc_cron_schedules`; it has neither `widgets` nor `sc_cron_schedule` | a widget table remains, or `sc_cron_schedule` is created |
| 2 | REQ-BDC-0107 | Compare v3 DDL with `V3_SCHEMA` | the created v3 statements match that text | the DDL is rewritten |
| 3 | REQ-BDC-0103 | Open a file whose `user_version` is 99 | error `BD_CACHE.SCHEMA_VERSION`; `user_version` is still 99 | open rewrites the version, or this code is used for a file whose `user_version` is already 3 |
| 4 | REQ-STORE-0002 | Open an unmigrated file whose `user_version` is already 3 and that still has `sc_cron_schedule`, produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs` | open fails `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`. This is not `BD_CACHE.SCHEMA_VERSION`: `user_version` is already 3. `user_version` stays 3. No second file. Ordinary reads stay failed. Recovery is criterion 12 (`REQ-BDC-0001`, `REQ-BDC-0103`) | open migrates silently, the error is `BD_CACHE.SCHEMA_VERSION`, ordinary reads succeed before migration, writes a sibling database, or the fixture is `tests/fixtures/v3-schema.sql` |
| 5 | ADR-BDC-0014 | Run the migrate command on that file | the same path now lists `bd-cache.sync.builtin` and `bd-cache.sync.python` from `sc_cron_schedules` only; `user_version` is 3; exactly one of the two rows is enabled when the source had one enabled row, and zero enabled rows stay zero | the scheduler still reads `sc_cron_schedule`, the names change, a source with one enabled row ends with both or neither enabled, or a source with zero enabled rows gains one |
| 6 | ADR-BDC-0014 | Migrate a file whose schedule rows include a five-field `expr` | the error is `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`, and it names each offending row and its expression. This is not `BD_CACHE.SCHEMA_VERSION`: `user_version` is already 3. The command changes nothing (`user_version` stays, `sc_cron_schedule` stays). Five fields are not rewritten to six and not normalized by prepending a field. Ordinary reads stay failed. Recovery is criterion 12 | the file changes, `user_version` changes, a five-field expr is rewritten to six, the error is `BD_CACHE.SCHEMA_VERSION`, ordinary reads succeed before migration, or the old table stays live as a fallback parser |
| 7 | REQ-BDC-0720 | The current built-in-run tests, against fake `bd` (`NFR-BDC-0005`) | one Rust run takes `tick_lease`, drains, visits each scope, and keeps the current hook assertions. Current Python-hook tests still run | a second `bd` implementation, a second SQLite file, a deleted Python-hook test, or new Monty hook behavior |
| 8 | ADR-BDC-0017 | `cargo tree` of the app daemon | no `bd-cache-store`, no root `crates/sc-cron` (0.2.0), and no path dependency on root `bd-cache-sync`. Registry `sc-cron` 0.5.0 may appear | `bd-cache-store` appears, the root `sc-cron` 0.2.0 member is in the app graph, or the daemon path-depends on root `bd-cache-sync` |
| 9 | REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | the daemon `FileSource` root: open uses defaults and records `dolt_database` and `project_id` from the metadata `FileSource`. d-3 criterion 6 is constrained_by evidence for this id, not a second root | open requires the toml, or reads either beads file with `sc_config::load` or `load_repo_config` |
| 10 | REQ-CRON-0015 | `cache schedule set\|show\|enable\|disable\|clear` and `sync use-python\|use-builtin` through the daemon | each verb reads and writes `sc_cron_schedules` via `Cron<SharedDb>` and `NewSchedule` (`REQ-BDC-0720`). The cron-parser seam is registry `sc-cron` 0.5.0 `CronExpr::parse`. `schedule set` and `sync use-python --cron` reject a five-field expression as `BD_CACHE.SCHEDULE_INVALID`, kind `invalid_input`, on field `cron`. Six-field, seven-field, and `@macro` expressions follow that parse. Do not normalize a five-field input by prepending a field. The help string and the five-field test-file edits are d-3 deliverable 1. d-2 does not edit those files. A not-yet-migrated file is criterion 12. Names stay `bd-cache.sync.builtin` and `bd-cache.sync.python` | a five-field expression is accepted or normalized by prepending a field, a migrated file's verb opens `sc_cron_schedule`, the verb uses the 0.2.0 scheduler, or the verb skips the daemon |
| 11 | the root package graph | From the repository root, `cargo metadata --locked` and `cargo build --workspace` | both succeed, and root `Cargo.lock` contains only local `sc-cron` 0.2.0 | either command fails, or root `Cargo.lock` contains registry `sc-cron` 0.5.0 |
| 12 | ADR-BDC-0014 | On the not-yet-migrated file from criterion 6, `schedule set` replaces the five-field expression, then migration is run again | `schedule set` updates that expression in `sc_cron_schedule` to a six- or seven-field expression and does not migrate the file; ordinary cache reads still fail until migration succeeds; the re-run then migrates the repaired rows onto `sc_cron_schedules` | `schedule set` cannot replace the stored expression, migration silently rewrites five fields to six, or ordinary cache reads succeed before migration succeeds |
| 13 | NFR-BDC-0007 | The daemon's `SharedDb` while a write or a sync tick holds the writer | one writer connection, the reader pool, a read does not wait behind a write or a sync tick, WAL, and schedule rows on that same file | a second writer connection, a second database file, or a read that blocks on the writer |

The moved `crates/bd-cache-store/tests/` suite, including `format_golden.rs`, is this sprint's proof. The same is true of every current test under `crates/bd-cache-sync/tests/`. This table does not retire any of them. Do not add `app/crates/daemon/tests/cache_schema.rs` as a replacement. New daemon tests belong under `app/crates/daemon/tests/**` and do not stand in for that suite.

## Required validation

From the repository root. The first two commands are the root-workspace build of dependents. They build `bd-cache-sync` with `sc-cron-0-2` because the root crates enable that feature. They are not d-3's phase-end gate.

```bash
cargo metadata --locked
cargo build --workspace
cargo test -p bd-cache-cli -p bd-cache-sync
cargo test --manifest-path app/Cargo.toml --locked
```

Check 8 is `cargo tree` of the app daemon package, not the root workspace graph. The app test does not enable `sc-cron-0-2`. Check 11 is the root lockfile: it contains only the `sc-cron` this sprint's mechanism claims, local 0.2.0. Do not add a CI workflow. The full root workspace gate is d-3, after `app/` and local `sc-cron` are gone.

## Dependencies

`must_follow` d-1. The artifact is the imported `app/` workspace: one `SharedDb`, `sc_cron_schedules` created, scaffold `sc_config::load`, the widget example gone, and the pairing test quarantined. It cannot move to a contract sprint without a fourth sprint.

Merge d-1 into this branch before every dev and fix round once d-1 is pushed. d-1's PR merges first. Do not wait for d-1 QA.

The CLI contract commands that call this daemon are d-3. Python `Cache.tick()` is later; this sprint does not open a connection for it.

## Out of this sprint

Contract command groups, the scaffold CLI's envelope, the Python wheel, release channels, MCP, auto-start, any sc-publish pin bump, Monty conversion, `PythonInvoker` work, and a Monty-over-Python hook redesign. If a later change must call something other than Rust, use Monty rather than Python. Do not delete `crates/bd-cache-store`, root `crates/sc-cron`, `crates/bd-cache-cli`, or `crates/bd-cache-py`. Do not delete a current Python-hook test.
