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
  - "docs/architecture.md"
  - "docs/bd-cache-store/architecture.md"
  - "crates/bd-cache-sync/**"
paths_to_delete: []
---

# Sprint d-2 — BD-CACHE schema and the sync cron job

## Outcome

The daemon's one `SharedDb` holds the current BD-CACHE file. V3 DDL and the extension tables stay byte for byte. `user_version` stays 3. Cron is the scaffold's: registry `sc-cron` 0.5.0 and `sc_cron_schedules`. Do not keep the local `sc-cron` 0.2.0 table shape or a second scheduler. An explicit migration moves existing `sc_cron_schedule` rows onto `sc_cron_schedules` in the same file. That is not a new cache schema. The built-in sync runs from that cron row through `sc-beads` and `sc-bd-cli`. Hooks and the optional consumer row prefer Monty. The current `bd-cache-store` body and every current store test move onto this open. `bd-cache-store` as the old `SqliteStore` opener is not what the daemon links. Repository config and `metadata.json` are read with sc-config `FileSource` layers.

`docs/architecture.md` means the `ADR-BDC-0014` section and the crate-layout rows that name the database owner. Record that the live schedule table is now the scaffold `sc_cron_schedules` on `SharedDb`, and that `user_version` stays 3. Do not rewrite unrelated ADRs. d-3 later adds the `bd-cache-daemon` row to the same file. `docs/bd-cache-store/architecture.md` gets the same migration note. `format_golden.rs` and `tests/fixtures/v3-schema.sql` move with the store tests.

`app/crates/schema/**`, `app/crates/store-sqlite/**`, `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, and `app/crates/daemon/src/cron.rs` are also on d-1's `owned_paths`. `docs/architecture.md` is also on d-3's. The phase plan records why those overlaps stay. This wave has no other sprint.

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

1. Port the current `bd-cache-store` body onto the scaffold store role (`REQ-BDC-0107`, `ADR-STORE-0001`, `ADR-STORE-0006`). `store-sqlite` applies the existing SQL with `SharedDb::apply_schema` on the writer thread. There is no second connection and no `ensure_column` helper. Do not put the `widgets` table back. Do not rewrite the v3 DDL or the extension tables. Bring every current test under `crates/bd-cache-store/tests/` with that body, including `format_golden.rs` and `tests/fixtures/v3-schema.sql`. Edit a test only so it follows who opens the file. The assertions stay. Do not add a replacement golden.
2. The cache SQL on a new file is the current text:
   - v3 DDL, byte for byte from `V3_SCHEMA` in `crates/bd-cache-store/src/schema.rs`.
   - Extension tables `scope`, `scope_member`, `ready_base`, `ready_base_blocked`, `tick_lease`, `hook_state`, `sync_run`, and the nullable columns already listed in that file (`ADR-STORE-0001`, `ADR-STORE-0006`).
   - `sc_cron_schedules` as the statement above.
   - No `widgets` table and no `sc_cron_schedule` table.
   - `PRAGMA user_version` set to 3 only when the file's version is 0. Any other nonzero version fails `BD_CACHE.SCHEMA_VERSION` and is left unchanged (`REQ-BDC-0103`).
3. Identity and repository settings move to sc-config (`REQ-BDC-0104`, `REQ-BDC-0810`). Do not keep `load_repo_config` as the reader, and do not add a config crate.
   - `sc_config::load` cannot do this. At `v0.5.0` it takes an `AppName` and reads only `./config` (`default.json` required, `local.json` optional, then the env prefix). `Loader` is `pub(crate)`. The contract still says bdc does not call `sc_config::load` for the beads file. That sentence stays true.
   - Enable sc-config feature `toml` (it is not a default feature). Load `<repo>/.beads/bd-cache.toml` with the `Layers` and `FileSource` sample above. A missing file contributes nothing and the defaults apply.
   - Load `metadata.json` with the second sample. The directory is `$BEADS_DIR` when that is set, otherwise `<repo>/.beads/`. The file supplies `dolt_database` and `project_id`. Extra JSON keys from bd are ignored by the identity type.
   - First open records those two fields into `meta`. A later open with a different `project_id` is `BD_CACHE.WRONG_DATABASE` (`REQ-BDC-0104`).
   - Drop a top-level `bd` key with a warning before `RepoConfig` sees the value (`REQ-BDC-0810`). The strip is that one step, not a second parser.
   - `BEADS_DIR`, the default path `.bd-cache/<dolt_database>.bd-cache.sqlite3`, and the portable-name checks stay application code on the loaded values. `schema_packages` stays opaque. If `SchemaPackageRef(toml::Value)` will not deserialize from sc-config's JSON value, change that newtype. Do not add a parser crate.
4. Migration command, executed only by the daemon on the open file (`ADR-BDC-0014`, `REQ-BDC-0720`):
   - Read `sc_cron_schedule` and `meta.sc_cron_schedule_version`. Version 2 is the known source.
   - Insert `sc_cron_schedules` rows named `bd-cache.sync.builtin` and `bd-cache.sync.python` when those source rows exist. Keep those stored names. `body` is a phase-h `Schedule` built with `NewSchedule`. `expr` must parse as phase-h `CronExpr`. A rejected expression aborts the migration and leaves the file's `user_version` at 3.
   - Preserve which single row is enabled (`REQ-BDC-0720`). The consumer row prefers Monty for a new script. The migrated `bd-cache.sync.python` row stays Python because that is what the file stored. Do not add a second consumer row.
   - Stop serving `sc_cron_schedule` in the same transaction (drop it, or leave it and never read it). Do not keep two live schedule stores.
   - Do not create another file.
   - Ordinary open does not run this migration. A file that still has `sc_cron_schedule` as its schedule store fails typed until the command runs (`REQ-BDC-0103`).
5. Edit `crates/bd-cache-sync` before the daemon path-depends on it. Today `run_builtin` and `TickLease` are behind feature `testing`, and the crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. `compose` opens `SqliteStore` and is not the daemon entry. The edit makes `run_builtin` callable on the default features and removes `bd-cache-store` and root `sc-cron` from the dependency set the daemon links. Keep `compose` out of that graph. Registry `sc-cron` is 0.5.0 and scaffold rusqlite is 0.43. Do not put root `sc-cron` 0.2.0 into the app workspace, and do not add it as a path dependency of the daemon.
6. After that edit, `app/crates/daemon/src/sync_job.rs` registers the built-in run on the daemon's `Cron<SharedDb>`, beside the `ProcessInvoker`, `PythonInvoker`, and `MontyInvoker` the scaffold already registers (`REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0727`, `REQ-BDC-0006`). The built-in row calls `bd_cache_sync::run_builtin`: `TickLease`, drain, every scope, post-sync hook `bd-cache.run.v1`, reply. Prefer a Monty script, through the registered `MontyInvoker`, for that hook and for a new consumer row whenever Monty can do the job. sc-cron 0.5.0's Monty target is in-process source (`cron_stop` / `cron_tick`). It is not the Python child `<absolute interpreter> -I -m bd_cache_rs.run post_sync <module:function>`. Use `PythonInvoker` only for a stored `bd-cache.sync.python` row and for a hook or script Monty cannot run (`REQ-BDC-0723`, `REQ-BDC-0724`). Registering `MontyInvoker` does not finish the Python wheel. Backend calls go through `sc-bd-cli` (`REQ-BDC-0006`). The daemon path-depends on `bd-cache`, `bd-cache-model`, `bd-cache-sync`, `sc-beads`, and `sc-bd-cli`. It does not depend on `bd-cache-store` or the root `sc-cron`. Wire that registration from `cron.rs` and `lib.rs`. Those two files, and `app/crates/daemon/Cargo.toml`, are the d-1 paths this sprint also edits.
7. The store operations the sync needs implement `CacheStore` and `DrainLock` over this `SharedDb`. WAL and the 5 s busy timeout still apply (`REQ-BDC-0103`). One `SharedDb` is the one connection (`NFR-BDC-0007`).

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | REQ-BDC-0107 | Open a new temp file | `user_version` is 3; `sqlite_master` has the v3 tables, the extension tables, and `sc_cron_schedules`; it has neither `widgets` nor `sc_cron_schedule` | a widget table remains, or `sc_cron_schedule` is created |
| 2 | REQ-BDC-0107 | Compare v3 DDL with `V3_SCHEMA` | the created v3 statements match that text | the DDL is rewritten |
| 3 | REQ-BDC-0103 | Open a file whose `user_version` is 99 | error `BD_CACHE.SCHEMA_VERSION`; `user_version` is still 99 | open rewrites the version |
| 4 | REQ-BDC-0103 | Open a golden unmigrated file (`crates/bd-cache-store/tests/fixtures/v3-schema.sql` plus the schedule table the golden describes) | open fails; `user_version` stays 3; no second file | open migrates silently, or writes a sibling database |
| 5 | ADR-BDC-0014 | Run the migrate command on that file | the same path now lists `bd-cache.sync.builtin` and `bd-cache.sync.python` from `sc_cron_schedules` only; `user_version` is 3 | the scheduler still reads `sc_cron_schedule`, or the names change |
| 6 | ADR-BDC-0014 | Migrate a row whose `expr` is five fields | typed failure; `sc_cron_schedule` still the only schedule data; `user_version` 3 | the old table stays live as a fallback parser |
| 7 | REQ-BDC-0720 | Trigger the built-in row against fake `bd` (`NFR-BDC-0005`) | one run takes `tick_lease`, drains, visits each scope, and invokes hook protocol `bd-cache.run.v1`. A Monty hook is the path when the hook is a Monty script. Python is used only when Monty cannot run it | a second `bd` implementation, a second SQLite file for the job, or a Python child for a hook that is Monty |
| 8 | ADR-RUN-0201 | `cargo tree` of the app daemon | no `bd-cache-store` and no root `crates/sc-cron` (0.2.0). Registry `sc-cron` 0.5.0 may appear | `bd-cache-store` appears, or the root `sc-cron` 0.2.0 member is in the app graph |
| 9 | REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | open uses defaults and records `dolt_database` and `project_id` from the metadata `FileSource` | open requires the toml, or reads either beads file with `sc_config::load` or `load_repo_config` |

The moved `crates/bd-cache-store/tests/` suite, including `format_golden.rs`, is this sprint's proof. The same is true of every current test under `crates/bd-cache-sync/tests/`. This table does not retire any of them. Do not add `app/crates/daemon/tests/cache_schema.rs` as a replacement.

## Required validation

```bash
cargo test -p bd-cache-sync --manifest-path Cargo.toml
cargo test --manifest-path app/Cargo.toml --locked
```

Check 8 is `cargo tree` of the app daemon package, not the root workspace graph. The full root workspace gate is d-3, after `app/` and local `sc-cron` are gone.

## Dependencies

`must_follow` d-1. The artifact is the imported `app/` workspace: one `SharedDb`, `sc_cron_schedules` created, scaffold `sc_config::load`, the widget example gone, and the pairing test quarantined. It cannot move to a contract sprint without a fourth sprint.

Merge d-1 into this branch before every dev and fix round once d-1 is pushed. d-1's PR merges first. Do not wait for d-1 QA.

The CLI contract commands that call this daemon are d-3. Python `Cache.tick()` is later; this sprint does not open a connection for it.

## Out of this sprint

Contract command groups, the scaffold CLI's envelope, the Python wheel, release channels, MCP, auto-start, and any sc-publish pin bump. Preferring Monty does not move those Python obligations into this sprint. Do not delete `crates/bd-cache-store`, root `crates/sc-cron`, `crates/bd-cache-cli`, or `crates/bd-cache-py`.
