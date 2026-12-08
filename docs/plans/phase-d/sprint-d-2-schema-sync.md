---
phase: d
status: planned
id: d-2
closure_type: integration
target_boundary: cache schema and sync job on SharedDb
track: schema
wave: 2
branch: sprint/d-2-schema-sync
worktree: sprint/d-2-schema-sync
recommended_agent: rust-developer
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
  - "app/crates/daemon/src/sync_job.rs"
  - "app/crates/daemon/tests/cache_schema.rs"
  - "docs/architecture.md" # ADR-BDC-0014 and the database-owner rows only
  - "docs/bd-cache-store/architecture.md" # migration note only
  - "crates/bd-cache-sync/**" # before the daemon path-depends on this crate
---

# Sprint d-2 — BD-CACHE schema and the sync cron job

## Outcome

The daemon's one `SharedDb` holds the BD-CACHE v3 file and the phase-h cron table. `sc_cron_schedules` is the only live schedule store. An explicit migration moves existing `sc_cron_schedule` rows into it in the same file. The built-in sync runs from that cron row through `sc-beads` and `sc-bd-cli`. Hooks and the optional consumer row prefer Monty. `bd-cache-store` is not opened. Repository config and `metadata.json` are read with sc-config `FileSource` layers, not with `load_repo_config`.

`docs/architecture.md` in `owned_paths` means the `ADR-BDC-0014` section and the crate-layout rows that name the database owner. Record that the live schedule table is now `sc_cron_schedules` on `SharedDb`, and that `user_version` stays 3. Do not rewrite unrelated ADRs. `docs/bd-cache-store/architecture.md` gets the same migration note. Do not delete the old golden; it is the picture of an unmigrated file.

## Deliverables

1. Replace the schema d-1 left after it deleted the widget example. `schema` defines `StorageRow` types and the SQL. `store-sqlite` applies it with `SharedDb::apply_schema` on the writer thread. There is no second connection and no `ensure_column` helper. Do not put the `widgets` table back.
2. New file SQL:
   - v3 DDL, byte for byte from `V3_SCHEMA` in `crates/bd-cache-store/src/schema.rs`.
   - Extension tables `scope`, `scope_member`, `ready_base`, `ready_base_blocked`, `tick_lease`, `hook_state`, `sync_run`, and the nullable columns already listed in that file (`ADR-STORE-0001`, `ADR-STORE-0006`).
   - `sc_cron_schedules` as phase-h defines it.
   - No `widgets` table and no `sc_cron_schedule` table.
   - `PRAGMA user_version` set to 3 only when the file's version is 0. Any other nonzero version fails `BD_CACHE.SCHEMA_VERSION` and is left unchanged (`REQ-BDC-0103`).
3. Identity and repository settings move to sc-config. Do not keep `load_repo_config` as the reader, and do not add a config crate.
   - `sc_config::load` cannot do this. At `v0.5.0` it takes an `AppName` and reads only `./config` (`default.json` required, `local.json` optional, then the env prefix). `Loader` is `pub(crate)`. The contract still says bdc does not call `sc_config::load` for the beads file. That sentence stays true.
   - Enable sc-config feature `toml` (it is not a default feature). Load `<repo>/.beads/bd-cache.toml` with `Layers` and `FileSource::new(path).optional()`. A missing file contributes nothing and the defaults apply.
   - Load `metadata.json` with a second `FileSource` on its own `Layers`. The directory is `$BEADS_DIR` when that is set, otherwise `<repo>/.beads/`. The file supplies `dolt_database` and `project_id`. Extra JSON keys from bd are ignored by the identity type.
   - First open records those two fields into `meta`. A later open with a different `project_id` is `BD_CACHE.WRONG_DATABASE` (`REQ-BDC-0104`).
   - Drop a top-level `bd` key with a warning before `RepoConfig` sees the value (`REQ-BDC-0810`). `FileSource::accepts` rejects unknown keys; it does not ignore one named key. The strip is that one step, not a second parser.
   - `BEADS_DIR`, the default path `.bd-cache/<dolt_database>.bd-cache.sqlite3`, and the portable-name checks stay application code on the loaded values. `schema_packages` stays opaque. If `SchemaPackageRef(toml::Value)` will not deserialize from sc-config's JSON value, change that newtype. Do not add a parser crate.
4. Migration command, executed only by the daemon on the open file:
   - Read `sc_cron_schedule` and `meta.sc_cron_schedule_version`. Version 2 is the known source (`ADR-BDC-0014`).
   - Insert `sc_cron_schedules` rows named `bd-cache.sync.builtin` and `bd-cache.sync.python` when those source rows exist. Keep those stored names. `body` is a phase-h `Schedule`. `expr` must parse as phase-h `CronExpr`. A rejected expression aborts the migration and leaves the file's `user_version` at 3.
   - Preserve which single row is enabled (`REQ-BDC-0720`). The consumer row prefers Monty for a new script. The migrated `bd-cache.sync.python` row stays Python because that is what the file stored. Do not add a second consumer row.
   - Stop serving `sc_cron_schedule` in the same transaction (drop it, or leave it and never read it). Do not keep two live schedule stores.
   - Do not create another file.
   - Ordinary open does not run this migration. A file that still has `sc_cron_schedule` as its schedule store fails typed until the command runs.
5. Edit `crates/bd-cache-sync` before the daemon path-depends on it. Today `run_builtin` and `TickLease` are behind feature `testing`, and the crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. `compose` opens `SqliteStore` and is not the daemon entry. The edit makes `run_builtin` callable on the default features and removes `bd-cache-store` and root `sc-cron` from the dependency set the daemon links. Keep `compose` out of that graph. Registry `sc-cron` is 0.5.0 and scaffold rusqlite is 0.43. Do not put root `sc-cron` 0.2.0 into the app workspace, and do not add it as a path dependency of the daemon.
6. After that edit, `app/crates/daemon/src/sync_job.rs` registers the built-in run on the daemon's `Cron<SharedDb>`, beside the `ProcessInvoker`, `PythonInvoker`, and `MontyInvoker` the scaffold already registers. The built-in row calls `bd_cache_sync::run_builtin`: `TickLease`, drain, every scope, post-sync hook `bd-cache.run.v1`, reply. Prefer a Monty script, through the registered `MontyInvoker`, for that hook and for a new consumer row whenever Monty can do the job. sc-cron 0.5.0's Monty target is in-process source (`cron_stop` / `cron_tick`). It is not the Python child `<absolute interpreter> -I -m bd_cache_rs.run post_sync <module:function>`. Use `PythonInvoker` only for a stored `bd-cache.sync.python` row and for a hook or script Monty cannot run (the isolated `bd_cache_rs` interpreter in `REQ-BDC-0723` and `REQ-BDC-0724`). Registering `MontyInvoker` does not finish the Python wheel. Backend calls go through `sc-bd-cli` (`REQ-BDC-0006`). The daemon path-depends on `bd-cache`, `bd-cache-model`, `bd-cache-sync`, `sc-beads`, and `sc-bd-cli`. It does not depend on `bd-cache-store` or the root `sc-cron`.
7. The store operations the sync needs implement `CacheStore` and `DrainLock` over this `SharedDb`. WAL and the 5 s busy timeout still apply (`REQ-BDC-0103`). One `SharedDb` is the one connection (`NFR-BDC-0007`).

## Acceptance criteria

| # | Check | Pass | Fail |
|---|---|---|---|
| 1 | Open a new temp file | `user_version` is 3; `sqlite_master` has the v3 tables, the extension tables, and `sc_cron_schedules`; it has neither `widgets` nor `sc_cron_schedule` | a widget table remains, or `sc_cron_schedule` is created |
| 2 | Compare v3 DDL with `V3_SCHEMA` | the created v3 statements match that text | the DDL is rewritten |
| 3 | Open a file whose `user_version` is 99 | error `BD_CACHE.SCHEMA_VERSION`; `user_version` is still 99 | open rewrites the version |
| 4 | Open a golden unmigrated file (`crates/bd-cache-store/tests/fixtures/v3-schema.sql` plus the schedule table the golden describes) | open fails; `user_version` stays 3; no second file | open migrates silently, or writes a sibling database |
| 5 | Run the migrate command on that file | the same path now lists `bd-cache.sync.builtin` and `bd-cache.sync.python` from `sc_cron_schedules` only; `user_version` is 3 | the scheduler still reads `sc_cron_schedule`, or the names change |
| 6 | Migrate a row whose `expr` is five fields | typed failure; `sc_cron_schedule` still the only schedule data; `user_version` 3 | the old table stays live as a fallback parser |
| 7 | Trigger the built-in row against fake `bd` (`NFR-BDC-0005`) | one run takes `tick_lease`, drains, visits each scope, and invokes hook protocol `bd-cache.run.v1`. A Monty hook is the path when the hook is a Monty script. Python is used only when Monty cannot run it | a second `bd` implementation, a second SQLite file for the job, or a Python child for a hook that is Monty |
| 8 | `cargo tree` of the app daemon | no `bd-cache-store` and no root `crates/sc-cron` (0.2.0). Registry `sc-cron` 0.5.0 may appear | `bd-cache-store` appears, or the root `sc-cron` 0.2.0 member is in the app graph |
| 9 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | open uses defaults and records `dolt_database` and `project_id` from the metadata `FileSource` | open requires the toml, or reads either beads file with `sc_config::load` or `load_repo_config` |

The root `format_golden` test is left describing the unmigrated file. This sprint's golden is `app/crates/daemon/tests/cache_schema.rs`.

## Dependencies

d-1. The CLI contract commands that call this daemon are d-3. Python `Cache.tick()` is later; this sprint does not open a connection for it.

## Out of this sprint

Contract command groups, the scaffold CLI's envelope, the Python wheel, release channels, MCP, auto-start, and any sc-publish pin bump. Preferring Monty does not move those Python obligations into this sprint.
