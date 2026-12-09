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
  sc_cron_schedules. The v3 DDL does not change. bd-cache-sync must drop
  bd-cache-store and root sc-cron from the graph the daemon links before
  the daemon path-depends on it. A separate sync sprint would lengthen
  d-1 → d-2 → d-3. Width stays 1.
must_follow:
  - d-1
parallel_safe: []
requirements:
  owns: []
  constrained_by:
    - REQ-BDC-0006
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
adrs:
  - ADR-STORE-0001
  - ADR-STORE-0006
  - ADR-BDC-0011
  - ADR-BDC-0014
  - ADR-SYNC-0008
  - ADR-RUN-0201
owned_paths:
  - "app/crates/schema/**"
  - "app/crates/store-sqlite/**"
  - "app/crates/daemon/Cargo.toml"
  - "app/crates/daemon/src/lib.rs"
  - "app/crates/daemon/src/cron.rs"
  - "app/crates/daemon/src/sync_job.rs"
  - "app/crates/daemon/src/beads_files.rs"
  - "app/crates/daemon/tests/**"
  - "app/boundaries/**"
  - "docs/architecture.md"
  - "docs/bd-cache-store/architecture.md"
  - "crates/bd-cache-sync/**"
  - "crates/bd-cache-model/**"
paths_to_delete: []
---

# Sprint d-2 — BD-CACHE schema and the sync cron job

## Binding owner instruction

Binding owner instruction: [intent.md](intent.md). Copy sources for this sprint are in Deliverables. Sprint count, width, schema, and `user_version` stay as intent and the phase wave table state them.

## Outcome

The daemon's one `SharedDb` holds the current BD-CACHE file. V3 DDL and the extension tables stay byte for byte. `user_version` stays 3. Cron is the scaffold's: registry `sc-cron` 0.5.0 `Cron<SharedDb>` and `NewSchedule` on `sc_cron_schedules`. Do not keep the local `sc-cron` 0.2.0 table shape or a second scheduler. An explicit migration moves existing `sc_cron_schedule` rows onto `sc_cron_schedules` in the same file. That is not a new cache schema. The built-in sync run is Rust: `bd_cache_sync::run_builtin` through `sc-beads` and `sc-bd-cli`. Do not add Monty conversion, `PythonInvoker` work, or a Monty-over-Python hook redesign. Leave the scaffold `MontyInvoker` registration, and do not build product behavior on it. Current Python-hook tests stay with the ported code. The current store body and every current store test move onto this open. `SqliteStore` is not what the daemon links. Repository config and `metadata.json` are read with sc-config `FileSource` layers. Copy sources are named in Deliverables.

`docs/architecture.md` means the `ADR-BDC-0014` section and the crate-layout rows that name the database owner. Record that the live schedule table is now the scaffold `sc_cron_schedules` on `SharedDb`, and that `user_version` stays 3. In that same section, add this adoption paragraph. Cited from sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`); this citation is that tag. Phase D adopts `ADR-RUN-0201` (Active): the daemon is the only process that opens the local database, clients use HTTP, a missing daemon is `DAEMON.NOT_RUNNING` and a non-zero exit, and report-only commands do not start the daemon. Phase D adopts `ADR-RUN-0204` (Deferred): auto-start stays deferred and this phase does not implement it. Do not rewrite unrelated ADRs. d-1's acceptance criteria that depend on those ADRs root at this section. d-3 later adds the `bd-cache-daemon` row to the same file. `docs/bd-cache-store/architecture.md` gets the same migration note. `format_golden.rs` and `tests/fixtures/v3-schema.sql` move with the store tests. The unmigrated schedule fixture is not that golden: it is a v2 `sc_cron_schedule` file produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs`.

`app/crates/schema/**`, `app/crates/store-sqlite/**`, `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, `app/crates/daemon/src/cron.rs`, and `app/boundaries/**` are also on d-1's `owned_paths`. `app/crates/daemon/tests/**` overlaps the daemon test files d-1 names. `docs/architecture.md`, `crates/bd-cache-sync/**`, and `crates/bd-cache-model/**` are also on d-3's. `crates/bd-cache-model/**` is edited here only when `SchemaPackageRef` must accept sc-config's JSON value. The phase plan records why those overlaps stay. This wave has no other sprint.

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

1. Copy `crates/bd-cache-store` (`src/schema.rs` (`V3_SCHEMA` and the extension tables), the store behavior, and `tests/` including `format_golden.rs` and `tests/fixtures/`) onto the scaffold store role (`REQ-BDC-0107`, `ADR-STORE-0001`, `ADR-STORE-0006`). `store-sqlite` applies the existing SQL with `SharedDb::apply_schema` on the writer thread. There is no second connection and no `ensure_column` helper. Do not put the `widgets` table back. Do not rewrite the v3 DDL or the extension tables. Bring every current test under `crates/bd-cache-store/tests/` with that body, including `format_golden.rs` and `tests/fixtures/v3-schema.sql`. Edit a test only so it follows who opens the file. The assertions stay. Do not add a replacement golden. `crates/bd-cache-store/tests/drain_lock.rs` follows the single `SharedDb` seam: two processes still contend for `FlockDrainLock` on the cache file that seam opens, and the assertions stay (one holder, the sibling `.drain.lock` path). `crates/bd-cache-store/tests/two_process_ingest.rs` follows that same seam: the parent's handle is the one `SharedDb` connection, the child ingests the same file, and the assertions stay (the parent reads the child's ingest). The seam move is the opener (`SharedDb`, not `SqliteStore`).
2. The cache SQL on a new file is the current text:
   - v3 DDL, byte for byte from `V3_SCHEMA` in `crates/bd-cache-store/src/schema.rs`.
   - Extension tables `scope`, `scope_member`, `ready_base`, `ready_base_blocked`, `tick_lease`, `hook_state`, `sync_run`, and the nullable columns already listed in that file (`ADR-STORE-0001`, `ADR-STORE-0006`).
   - `sc_cron_schedules` as the statement above.
   - No `widgets` table and no `sc_cron_schedule` table.
   - `PRAGMA user_version` set to 3 only when the file's version is 0. Any other nonzero version fails `BD_CACHE.SCHEMA_VERSION` and is left unchanged (`REQ-BDC-0103`).
3. Identity and repository settings move to sc-config (`REQ-BDC-0104`, `REQ-BDC-0810`). Copy source: `crates/bd-cache-store/src/location.rs` and `crates/bd-cache-store/tests/location.rs`. The beads `FileSource` loader lives in `app/crates/daemon/src/beads_files.rs`. Do not keep `load_repo_config` as the reader, and do not add a config crate. `beads_dir` stays as the name of the path rule.
   - `sc_config::load` cannot do this. At `v0.5.0` it takes an `AppName` and reads only `./config` (`default.json` required, `local.json` optional, then the env prefix). `Loader` is `pub(crate)`. The contract still says bdc does not call `sc_config::load` for the beads file. That sentence stays true.
   - Enable sc-config feature `toml` (it is not a default feature). Load `<repo>/.beads/bd-cache.toml` with the `Layers` and `FileSource` sample above. A missing file contributes nothing and the defaults apply.
   - Load `metadata.json` with the second sample. The directory is `$BEADS_DIR` when that is set, otherwise `<repo>/.beads/`. The file supplies `dolt_database` and `project_id`. Extra JSON keys from bd are ignored by the identity type.
   - First open records those two fields into `meta`. A later open with a different `project_id` is `BD_CACHE.WRONG_DATABASE` (`REQ-BDC-0104`).
   - Drop a top-level `bd` key with a warning before `RepoConfig` sees the value (`REQ-BDC-0810`). The strip is that one step, not a second parser.
   - `BEADS_DIR`, the default path `.bd-cache/<dolt_database>.bd-cache.sqlite3`, and the portable-name checks stay application code on the loaded values, copied from `location.rs`. `schema_packages` stays opaque. If `SchemaPackageRef(toml::Value)` in `crates/bd-cache-model/src/config.rs` will not deserialize from sc-config's JSON value, change that newtype. That is the only edit under `crates/bd-cache-model/**`. Do not add a parser crate.
4. Migration command, executed only by the daemon on the open file (`ADR-BDC-0014`, `REQ-BDC-0720`). Copy sources: `crates/bd-cache-store/src/schedule.rs` (the v2 `sc_cron_schedule` writer) and `crates/bd-cache-sync/src/{cron,schedule}.rs` (the row operations, adapted onto `NewSchedule`).
   - Read `sc_cron_schedule` and `meta.sc_cron_schedule_version`. Version 2 is the known source. The unmigrated fixture is a v2 `sc_cron_schedule` file produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs`, not by `tests/fixtures/v3-schema.sql`.
   - Insert `sc_cron_schedules` rows named `bd-cache.sync.builtin` and `bd-cache.sync.python` when those source rows exist. Keep those stored names. `body` is a phase-h `Schedule` built with `NewSchedule`. `expr` must parse as phase-h `CronExpr`. A rejected expression aborts the migration and leaves the file's `user_version` at 3.
   - After migration, exactly one of the two rows is enabled when the source had one enabled row, and zero enabled rows stay zero (`REQ-BDC-0720`). Keep the stored names. Do not retarget a row at Monty, and do not add `PythonInvoker` work. Do not add a second consumer row.
   - Stop serving `sc_cron_schedule` in the same transaction (drop it, or leave it and never read it). Do not keep two live schedule stores.
   - Do not create another file.
   - Ordinary open does not run this migration. A file that still has `sc_cron_schedule` as its schedule store fails typed until the command runs (`REQ-BDC-0103`).
5. Copy-then-adapt the `bd-cache-sync` modules the daemon links, onto registry `sc-cron` 0.5.0 `Cron<SharedDb>` and `NewSchedule`, before the daemon path-depends on the crate. Source files: `crates/bd-cache-sync/src/{run,lease,schedule,control,cron,job,python_job,mode_lock,compose,front_end}.rs` and `crates/bd-cache-sync/src/health.rs`. Today `run_builtin` and `TickLease` are behind feature `testing`, and the crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. The daemon's graph drops `bd-cache-store` and root `sc-cron` 0.2.0. Registry `sc-cron` is 0.5.0. Do not put root `sc-cron` 0.2.0 into the app workspace, and do not add it as a path dependency of the daemon.

   Modules that still need the 0.2.0 API during d-2 sit behind the non-default feature `sc-cron-0-2`. Only the root workspace builds that feature: `bd-cache-cli` (and `bd-cache-py`) depend on `bd-cache-sync` with `sc-cron-0-2`, and this crate's dev-dependency on itself enables it so the root test build still compiles those callers. The app daemon does not enable `sc-cron-0-2`. The registry `sc-cron` 0.5.0 dependency is optional and is enabled only on the daemon's path dependency, so the root graph does not contain both local `sc-cron` 0.2.0 and registry `sc-cron` 0.5.0. d-3 deletes `sc-cron-0-2` when it deletes local `crates/sc-cron`, and d-3 may edit `crates/bd-cache-sync/**` for that deletion only.

   | Module | Source | Disposition |
   |---|---|---|
   | compose | `src/compose.rs` | Opens `SqliteStore` and `CacheScheduleStore`. Not in the daemon graph. Behind `sc-cron-0-2` for the root workspace. |
   | schedule | `src/schedule.rs` | Daemon links it. Adapt `set\|show\|enable\|disable\|clear` and `use-python\|use-builtin` onto `NewSchedule` and `sc_cron_schedules` through `Cron<SharedDb>`. The 0.2.0 `ScheduleStore` callers stay behind `sc-cron-0-2`. |
   | cron | `src/cron.rs` | Daemon links cron run. Adapt onto `Cron<SharedDb>`. The 0.2.0 worker path stays behind `sc-cron-0-2`. |
   | job | `src/job.rs` | Daemon links the built-in job. Adapt `BuiltinSyncJob` onto the 0.5.0 `Job` that `Cron<SharedDb>` runs. The 0.2.0 `TargetResolver` stays behind `sc-cron-0-2`. |
   | python_job | `src/python_job.rs` | Still calls the 0.2.0 `PythonHook` / `Job` API. Behind `sc-cron-0-2` during d-2. The stored name `bd-cache.sync.python` stays. Do not add `PythonInvoker` work and do not retarget the row at Monty. |
   | control | `src/control.rs` | No sc-cron types (`StopFlag`, `Budget`). Copy into both graphs. |
   | mode_lock | `src/mode_lock.rs` | File lock, no sc-cron types. Copy into both graphs. |
   | front_end | `src/front_end.rs` | `execute` and `FrontEnd::api_error`. Adapt `execute`'s schedule bound from `ScheduleStore` to the `Cron<SharedDb>` seam for the daemon. The 0.2.0 bound stays behind `sc-cron-0-2`. d-3's route calls this function. |
   | run | `src/run.rs` | `run_builtin`. Daemon links it on the features the daemon builds. It does not name the 0.2.0 scheduler. Copy. |
   | lease | `src/lease.rs` | `TickLease` is what the daemon links. `run_id_on`'s `sc_cron::Clock` bound stays behind `sc-cron-0-2`. |
   | health | `src/health.rs` | `execute_api` and `sync_facts`. Adapt the daemon read onto `sc_cron_schedules`. The 0.2.0 `ScheduleStore` read stays behind `sc-cron-0-2`. |
   | cron_rows | `tests/cron_rows.rs` | 0.2.0 `ScheduleStore` and `ManualClock`. Behind `sc-cron-0-2` on the root test build. Assertions stay. |
   | cron_hurry | `tests/cron_hurry.rs` | 0.2.0 worker stop. Behind `sc-cron-0-2`. Assertions stay. |
   | schedule_switch | `tests/schedule_switch.rs` | 0.2.0 `sc_cron_schedule` enabled-row switch. Behind `sc-cron-0-2`. Assertions stay. The daemon's enabled-row rule is acceptance criterion 5. |
   | job_threading | `tests/job_threading.rs` | `join_idle` on the cache mutex. No 0.2.0 scheduler types. Copy. Assertions stay. |
   | compose | `tests/compose.rs` | `compose` / `SqliteStore`. Behind `sc-cron-0-2`. Assertions stay. |
   | builtin_run | `tests/builtin_run.rs` | `run_builtin` (lease, drain, scopes, hook). Copy onto the daemon-linked run. Assertions stay. |
6. After that edit, `app/crates/daemon/src/sync_job.rs` registers the Rust built-in run on the daemon's `Cron<SharedDb>` (`REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0727`, `REQ-BDC-0006`). The built-in row calls `bd_cache_sync::run_builtin`: `TickLease`, drain, every scope, the current post-sync hook behavior that already ships, then the reply. Leave the scaffold `MontyInvoker` registration in `cron.rs`. Do not build product behavior on it. Do not add `PythonInvoker` work. Do not delete a current Python-hook test. Backend calls go through `sc-bd-cli` (`REQ-BDC-0006`). The daemon path-depends on `bd-cache`, `bd-cache-model`, `bd-cache-sync`, `sc-beads`, and `sc-bd-cli`. It does not depend on `bd-cache-store` or the root `sc-cron`. Wire that registration from `cron.rs` and `lib.rs`. Those two files, and `app/crates/daemon/Cargo.toml`, are the d-1 paths this sprint also edits. Record the new path-dependency edges in `app/boundaries/**` (`bd-cache`, `bd-cache-model`, `bd-cache-sync`, `sc-beads`, `sc-bd-cli`). Do not add an edge to `bd-cache-store` or root `sc-cron`. New daemon tests of the migration, the `FileSource` loader, and this registration live under `app/crates/daemon/tests/**`.
7. The store operations the sync needs implement `CacheStore` and `DrainLock` over this `SharedDb`. Copy sources: `crates/bd-cache-store/src/{store,lock,registry,codec}.rs`. WAL and the 5 s busy timeout still apply (`REQ-BDC-0103`). One `SharedDb` is the one connection (`NFR-BDC-0007`). `FlockDrainLock` stays the name of the flock `DrainLock`. `SqliteStore` and `CacheScheduleStore` do not stay as the daemon's openers.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | REQ-BDC-0107 | Open a new temp file | `user_version` is 3; `sqlite_master` has the v3 tables, the extension tables, and `sc_cron_schedules`; it has neither `widgets` nor `sc_cron_schedule` | a widget table remains, or `sc_cron_schedule` is created |
| 2 | REQ-BDC-0107 | Compare v3 DDL with `V3_SCHEMA` | the created v3 statements match that text | the DDL is rewritten |
| 3 | REQ-BDC-0103 | Open a file whose `user_version` is 99 | error `BD_CACHE.SCHEMA_VERSION`; `user_version` is still 99 | open rewrites the version |
| 4 | REQ-BDC-0103 | Open an unmigrated v2 `sc_cron_schedule` file produced by `crates/bd-cache-store/src/schedule.rs` and `tests/schedule_store.rs` | open fails; `user_version` stays 3; no second file | open migrates silently, writes a sibling database, or the fixture is `tests/fixtures/v3-schema.sql` |
| 5 | ADR-BDC-0014 | Run the migrate command on that file | the same path now lists `bd-cache.sync.builtin` and `bd-cache.sync.python` from `sc_cron_schedules` only; `user_version` is 3; exactly one of the two rows is enabled when the source had one enabled row, and zero enabled rows stay zero | the scheduler still reads `sc_cron_schedule`, the names change, a source with one enabled row ends with both or neither enabled, or a source with zero enabled rows gains one |
| 6 | ADR-BDC-0014 | Migrate a row whose `expr` is five fields | typed failure; `sc_cron_schedule` still the only schedule data; `user_version` 3 | the old table stays live as a fallback parser |
| 7 | REQ-BDC-0720 | The current built-in-run tests, against fake `bd` (`NFR-BDC-0005`) | one Rust run takes `tick_lease`, drains, visits each scope, and keeps the current hook assertions. Current Python-hook tests still run | a second `bd` implementation, a second SQLite file, a deleted Python-hook test, or new Monty hook behavior |
| 8 | ADR-RUN-0201 | `cargo tree` of the app daemon | no `bd-cache-store` and no root `crates/sc-cron` (0.2.0). Registry `sc-cron` 0.5.0 may appear | `bd-cache-store` appears, or the root `sc-cron` 0.2.0 member is in the app graph |
| 9 | REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | open uses defaults and records `dolt_database` and `project_id` from the metadata `FileSource` | open requires the toml, or reads either beads file with `sc_config::load` or `load_repo_config` |
| 10 | REQ-BDC-0720 | `cache schedule set\|show\|enable\|disable\|clear` and `sync use-python\|use-builtin` through the daemon | each verb reads and writes `sc_cron_schedules` via `Cron<SharedDb>` and `NewSchedule`. Names stay `bd-cache.sync.builtin` and `bd-cache.sync.python` | the verb opens `sc_cron_schedule`, uses the 0.2.0 scheduler, or skips the daemon |

The moved `crates/bd-cache-store/tests/` suite, including `format_golden.rs`, is this sprint's proof. The same is true of every current test under `crates/bd-cache-sync/tests/`. This table does not retire any of them. Do not add `app/crates/daemon/tests/cache_schema.rs` as a replacement. New daemon tests belong under `app/crates/daemon/tests/**` and do not stand in for that suite.

## Required validation

From the repository root. The first two commands are the root-workspace build of dependents. They build `bd-cache-sync` with `sc-cron-0-2` because the root crates enable that feature. They are not d-3's phase-end gate.

```bash
cargo build --workspace
cargo test -p bd-cache-cli -p bd-cache-sync
cargo test --manifest-path app/Cargo.toml --locked
```

Check 8 is `cargo tree` of the app daemon package, not the root workspace graph. The app test does not enable `sc-cron-0-2`. The full root workspace gate is d-3, after `app/` and local `sc-cron` are gone.

## Dependencies

`must_follow` d-1. The artifact is the imported `app/` workspace: one `SharedDb`, `sc_cron_schedules` created, scaffold `sc_config::load`, the widget example gone, and the pairing test quarantined. It cannot move to a contract sprint without a fourth sprint.

Merge d-1 into this branch before every dev and fix round once d-1 is pushed. d-1's PR merges first. Do not wait for d-1 QA.

The CLI contract commands that call this daemon are d-3. Python `Cache.tick()` is later; this sprint does not open a connection for it.

## Out of this sprint

Contract command groups, the scaffold CLI's envelope, the Python wheel, release channels, MCP, auto-start, any sc-publish pin bump, Monty conversion, `PythonInvoker` work, and a Monty-over-Python hook redesign. If a later change must call something other than Rust, use Monty rather than Python. Do not delete `crates/bd-cache-store`, root `crates/sc-cron`, `crates/bd-cache-cli`, or `crates/bd-cache-py`. Do not delete a current Python-hook test.
