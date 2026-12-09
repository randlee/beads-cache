# Phase D — scaffold beads-cache from sc-runtime v0.5.0

Status: planned. The phase decision is made: follow sc-runtime tag `v0.5.0`, not Phase C. `origin/integrate/phase-h` (`51e7fb42`) is the ancestor of that tag, not the bytes this phase generates from. This document is the sprint breakdown. It does not implement product code.

Plan branch: `plan/phase-d`, cut from `develop` at `4855f43`. Integration branch `integrate/phase-d` is cut later from `develop`. Sprint branches `sprint/d-<n>-<slug>` cut from that integration branch. This planning pass does not create or push them.

Parent epic: `bdc-vqt` (open). Child tasks: `bdc-vqt.1` (d-1), `bdc-vqt.2` (d-2, blocked by d-1), `bdc-vqt.3` (d-3, blocked by d-2). Do not close `bdc-vqt` in this pass.

## Binding owner instruction

This instruction binds every sprint. Copy the current design where possible, then change only what must adapt. Reference the existing code by path. Do not redesign a crate whose seam did not move.

d-1 copies the scaffold only (`designed/` from scratch `a488b21` as `app/`), not the product crates. d-2 copies `crates/bd-cache-store` (`src/schema.rs`, the store behavior, and `tests/` including `format_golden.rs` and `tests/fixtures/`) and `crates/bd-cache-sync` (`run_builtin` in `src/run.rs`, `TickLease` in `src/lease.rs`, and `tests/`). d-3 copies `crates/bd-cache-cli` (the `bdc` contract implementation and `tests/`) and then folds every public crate into `crates/` under its existing name. Copy `crates/bd-cache`, `crates/bd-cache-model`, `crates/bd-cache-api`, `crates/bd-cache-py`, `crates/sc-beads`, and `crates/sc-bd-cli` as-is unless a seam forces an edit.

Adapt only the scaffold `SharedDb` open, cron storage on `sc_cron_schedules` and registry `sc-cron` 0.5.0 (same-file migration from `sc_cron_schedule`), the CLI talking to the daemon, and the d-3 fold that deletes `app/` and local `crates/sc-cron`. All existing tests are copied over. A test changes only to follow a seam that moved. Public interfaces stay the same. The BD-CACHE schema stays byte for byte. `user_version` stays 3. Still three sprints, width 1. Critical path d-1 → d-2 → d-3. Do not add a sprint.

## Pin

| Item | Value |
|---|---|
| Generate pin | tag `v0.5.0` = `7fbfe33789d476da2d121e41aee1a25824085273` |
| Phase-h ancestor | `51e7fb42a71c78c50bccd66e5184925403656402` only. Not the generate input. |
| Command that produced `designed/` | `just new <dest> --var-file answers.json --release` from a checkout of that tag |
| Answers | `project_name=bd-cache`, `db=sqlite`, `cron=true`, `mcp=false`, `licence=MIT` |
| Dependency mode | crates.io `0.5.0`. No `[patch.crates-io]`. |
| Import source | `designed/` in scratch commit `a488b21c9ea15d228ec11daee7c0c11b2c278740` on `scratch/phase-d-scaffold` |

`db` defaults to `sqlite`. `cron` defaults to false, so the answers file must set `cron=true`. `docs/generation.md` still describes four keys and omits `cron`; `wizard/answers.schema.json` includes `cron`. The answers file follows the schema. `mcp=false` because MCP is later. `licence=MIT` matches the root workspace license.

`scripts/new_project.py` refuses an existing destination (`GEN.DEST_CONFLICT`). Generate into an empty directory, then import the generated project as `app/` in this repo. `app/` is its own Cargo workspace. It is not a second cache database.

Generated crates, `publish = false`, version `0.1.1`: `api-types`, `cli`, `daemon`, `schema`, `service`, `store-sqlite`, plus `config/default.json`. The prefix hook names packages `<project>-<role>` (`bd-cache-cli`, `bd-cache-daemon`, and so on) inside `app/`. Framework crates are dependencies, not copies: `sc-storage`, `sc-runtime-db-sqlite`, `sc-cron`, `sc-config`, `sc-runtime`, and, because `cron=true`, `sc-invoke` and `monty-invoke`. The generated manifests say workspace version `0.5.0`.

A designed generate on 2026-12-08 (`scratch/phase-d-scaffold/designed`, written up in `designed/ASSESSMENT.md` on scratch commit `a488b21`) ran `just new <dest> --var-file answers.json --release` from tag `v0.5.0` (`7fbfe337`). It resolved crates.io `sc-runtime`, `sc-runtime-db-sqlite`, `sc-cron`, and `sc-config` at `0.5.0`, with rusqlite `0.43.0`. There was no `[patch.crates-io]`. `just new` itself exited 1 in `just test`: `architecture_lists_adr_run_0305_once` reads `../../../docs/architecture.md`, which inside this repo is beads-cache's architecture doc and does not contain `ADR-RUN-0305`. `cargo check --locked` then passed. Raw `cargo generate` is not the designed command; it leaves `AGENTS.md.j2` and `CLAUDE.md.j2` unrendered. `51e7fb42` is only the phase-h ancestor, 39 commits before the tag. Tool bugs in the generator and the template, including that pairing test and the four-key paragraph in `docs/generation.md`, are filed against sc-runtime separately. They are not children of `bdc-vqt`. d-1 still deletes or quarantines the copied test, because `cargo test` of `app/` fails until it stops reading the host architecture doc.

Start from `designed/`. Do not cherry-pick `a488b21` onto the integration branch. That commit adds three things: `designed/` (the `just new --release` tree), `scaffold/` (the earlier raw `cargo generate`, with `AGENTS.md.j2` and `CLAUDE.md.j2` still unrendered), and `designed/ASSESSMENT.md`. Cherry-picking it would import the wrong tree and would not place the application at `app/`. d-1 copies `designed/` to `app/`. Re-running `just new` inside this repo is not required for the import, and that command exits 1 in `just test` until the pairing test is gone. Do not move git branches. Do not import `scaffold/`.

The root workspace stays on `rusqlite` 0.41 (`Cargo.toml`) and the local member `crates/sc-cron` at 0.2.0. Those are the old SQL owner and the old scheduler. Cargo cannot put that member and registry `sc-cron` 0.5.0 in one package graph under the same name, which is why the generated project is a separate workspace. The app workspace does not gain the root `sc-cron` 0.2.0 member. The new daemon does not open `SqliteStore` and does not link the local `sc-cron`. Scaffold rusqlite is 0.43.

## Write measurement

`docs/benchmarks/phase-h/sqlite-write.md` records write median `159790.46` rows/s and transaction median `25909.63` rows/s. Source commit `48f8ed02a4fc0c22bad8226768f141f639094c3b`, an ancestor of the phase-h commit `51e7fb42`. Tag `benchmark-v0.5.0`. Those numbers are not a measurement of tag `v0.5.0` (`7fbfe337`).

`NFR-DBSQ-0001` at the phase-h ancestor is Proposed. Its text asks for at least 140,000 write rows/s and 24,000 transaction rows/s. Phase D cites the recorded campaign. It does not re-run it and does not adopt that proposed NFR as a beads-cache gate.

## Binding decisions

Recorded for this plan (owner, 2026-12-08). Sprint acceptance below matches them. No new child of `bdc-vqt` is added: none of these is a new sprint or a blocker outside d-1, d-2, and d-3.

1. Phase D cron and sync work is Rust. Calling anything other than Rust is out of scope. Do not make Monty conversion, `PythonInvoker` work, or a Monty-over-Python hook redesign a sprint deliverable. If a later change must call something other than Rust, use Monty rather than Python. Do not implement that here. The scaffold may already register `MontyInvoker`; leave that registration, and do not build product behavior on it. Do not delete a current Python-hook test, and do not add new Monty hook work.
2. Configuration moves to sc-config. Do not keep `load_repo_config` as the long-term reader, and do not add a config crate. `sc_config::load` cannot read an optional explicit path. The beads files become `FileSource` layers.
3. The widgets table, widget CLI, and `widgets.db` are the sc-runtime example application. d-1 removes them. They are not product tables.
4. d-1 deletes or quarantines `app/crates/schema/tests/pairing.rs` `architecture_lists_adr_run_0305_once`. `cargo check` can pass while that test still reads the host `docs/architecture.md`. `cargo test` cannot.
5. d-2 edits `bd-cache-sync` before the daemon path-depends on it. `run_builtin` is behind feature `testing`. The crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. Registry `sc-cron` is 0.5.0. Do not put root `sc-cron` 0.2.0 into the app workspace.
6. The generate pin is `v0.5.0` = `7fbfe337`. `51e7fb42` is only the phase-h ancestor.

sc-publish is not one of these tasks. sc-runtime `v0.5.0` vendors sc-publish `595e65ce` (PR #261). sc-publish `origin/develop` is `d6e87c2` (PR #263), two commits later: an optional preflight channel input so strict sc-compose does not fail with `ERR_VAL_UNDECLARED_TOKEN`. That fix is already merged. `designed/` does not install sc-publish and its only workflow is `ci.yml`, not a release workflow. beads-cache's pin `66d11b2e34d638f9e9239c23621744cb971cee3d` in `release/sc-publish-pin.toml` is an ancestor of `595e65ce`. A later consumer pin bump is optional if strict preflight rendering is required. This plan does not add a sprint for it and does not change the sc-publish repo.

## Decisions

Owner confirmation, binding. Do not reopen it.

SQLite and cron are the sc-runtime scaffold's, as generated: `SharedDb`, registry `sc-cron` 0.5.0, and the scaffold schedule table `sc_cron_schedules`. The cron schema may change from today's `sc_cron_schedule`. Do not keep the local `sc-cron` 0.2.0 table shape or a second scheduler. The BD-CACHE schema does not change: v3 DDL and the extension tables stay byte for byte, and `user_version` stays 3. All current tests are brought over. All public interfaces stay the same. Sprint count stays 3, width stays 1, `app/` stays side-by-side during the port, and d-3 folds the public crates into `crates/` under the same names.

### One database, scaffold schedule table

The daemon opens one cache file through `SharedDb`. `SharedDb::apply_schema` runs application SQL on the writer thread. The application owns the SQL and the `StorageRow` types. The scaffold has no migration crate and no `ensure_column`.

The live cron table is the generated `sc_cron_schedules`:

```sql
CREATE TABLE IF NOT EXISTS sc_cron_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    body TEXT NOT NULL
);
```

`body` is the phase-h `Schedule` JSON. This is not `sc_cron_schedule`.

BD-CACHE identity that still holds on that file:

- `PRAGMA user_version` stays 3. `SCHEMA_VERSION` is 3. A nonzero other version is `BD_CACHE.SCHEMA_VERSION`. Version 0 is initialized. Open does not change `user_version` (`REQ-BDC-0103`).
- v3 tables and indexes stay the text in `crates/bd-cache-store/src/schema.rs`: `meta`, `beads`, `edges`, `journal`, `sync_state`.
- Extensions stay additive (`ADR-STORE-0001`, `ADR-STORE-0006`): `scope`, `scope_member`, `ready_base`, `ready_base_blocked`, `tick_lease`, `hook_state`, `sync_run`, plus the nullable columns the store already adds.
- `meta` still records `dolt_database` and `project_id`. A different `project_id` is `BD_CACHE.WRONG_DATABASE` (`REQ-BDC-0104`).
- `crates/bd-cache-store/tests/format_golden.rs` and `tests/fixtures/v3-schema.sql` move with the store tests. They are not left behind for a new golden to replace.

`sc_cron_schedule` and `sc_cron_schedule_version=2` are the pre-migration schedule. After migration they are not a live store, and the 0.2.0 column shape is not kept beside `sc_cron_schedules`. New files do not create `sc_cron_schedule`. There is one scheduler, the scaffold's.

Migration is explicit, in the same file, run by the daemon:

- Copy each `sc_cron_schedule` row into `sc_cron_schedules`. Keep the stored names `bd-cache.sync.builtin` and `bd-cache.sync.python`. Map `expr` through phase-h `CronExpr` (six or seven fields, or the `@hourly` / `@daily` / `@weekly` / `@monthly` / `@yearly` aliases). A stored expression phase-h rejects fails the migration with a typed error. It does not leave the old table serving that row.
- The built-in row's job is the Rust `bd_cache_sync::run_builtin`. Keep the stored names `bd-cache.sync.builtin` and `bd-cache.sync.python`, and keep at most one of those rows enabled (`REQ-BDC-0720`). Do not add a second consumer row. Do not retarget either row at Monty or add `PythonInvoker` work. Current Python-hook tests move with the port and stay.
- Drop `sc_cron_schedule` in that same transaction, or leave it unreadable by the scheduler. The scheduler's only table is `sc_cron_schedules`.
- `user_version` stays 3. The path stays the same file. No sibling database is created.

Ordinary open of a file that still has a live `sc_cron_schedule` and no completed migration fails typed, does not bump `user_version`, and does not create another file. Ordinary open does not migrate (`REQ-BDC-0103`).

### The daemon is the only opener

`ADR-RUN-0201`: the daemon is the only process that opens the local database; clients use HTTP; a missing daemon is `DAEMON.NOT_RUNNING` and a non-zero exit; report-only commands do not start the daemon. Auto-start stays deferred (`ADR-RUN-0204`).

The Phase D CLI talks to the daemon for cache operations. It does not link `sc-runtime-db-sqlite` or rusqlite, and it does not construct `SqliteStore`. The contract's JSON envelope and exits 0, 2, and 3 stay (`docs/bd-cache-cli/contract.md`). `DAEMON.NOT_RUNNING` is that envelope with a contract failure exit, not the scaffold example's exit 1. d-1 removes the widget HTTP routes, the widget CLI, and `widgets.db`. The generated CLI's text default and exit 1 are not `bdc`; d-3 replaces them. On the generated CLI, JSON is opt-in via `--json` and a missing daemon exits 1. That is d-1's scaffold check. It is not d-3's contract check.

`NFR-BDC-0002` (CLI `get` under 50 ms) is measured against this daemon hop. Missing the bound does not authorize the CLI to open the file.

### Config

Configuration moves to sc-config. `crates/bd-cache-store/src/location.rs` (`load_repo_config`) is not the long-term reader. Do not add a config crate. Types stay `bd_cache_model::RepoConfig` and the identity fields `dolt_database` and `project_id`.

`sc_config::load` at `v0.5.0` cannot read an optional explicit path. Its signature is `load<T>(app: AppName)`. It joins the current directory with `config`, requires `default.json`, optionally reads `local.json`, then the env prefix. `Loader` is `pub(crate)`, so the application cannot retarget that preset. Calling `load` on `.beads/bd-cache.toml` is the wrong entry, and the contract sentence that bdc does not call `sc_config::load` stays true (`docs/bd-cache-cli/contract.md` §2).

The public types that do take an explicit path are `Layers` and `FileSource`. `FileSource::new(path).optional()` is the optional-file source. Extension `.toml` parses only when feature `toml` is enabled. That feature is not a default. `.json` parses with no feature. d-2 enables `sc-config`'s `toml` feature on the daemon. Phase D does not wait for a new `load` signature. The contract's request for a file source with an explicit path, where a missing file is allowed, is this `FileSource`.

The daemon uses two stacks, because the files are different documents:

| File | Who reads it | sc-config source |
|---|---|---|
| `config/default.json`, optional `local.json`, scaffold env prefix | scaffold process (transport, cron caps) | `sc_config::load` |
| `<repo>/.beads/bd-cache.toml` | daemon, when opening a repository | `FileSource::new(path).optional()` on `Layers`. A missing file contributes nothing |
| `metadata.json` from `$BEADS_DIR` when that is set, otherwise `<repo>/.beads/` | daemon | `FileSource::new(path)` on its own `Layers`. Required for identity. Supplies `dolt_database` and `project_id` |

Path rules that stay application code on the loaded values, not a second parser: `BEADS_DIR`, the default `.bd-cache/<dolt_database>.bd-cache.sqlite3`, relative `cache_path` against the repo root, and the portable-name checks. Precedence stays flag > env > TOML > default (`REQ-BDC-0810`). `BD_CACHE__*` can be an `EnvSource` on the toml stack. The CLI still does not point `sc_config::load` at the beads file, and it does not treat `config/default.json` as `bd-cache.toml`.

A top-level `bd` key is still dropped with a warning and is never taken from the TOML (`REQ-BDC-0810`, contract §2). `FileSource::accepts` rejects unknown keys. It does not ignore one named key. The strip is a step on the parsed value before `RepoConfig`, which has `deny_unknown_fields`. `schema_packages` stays opaque. If `SchemaPackageRef(toml::Value)` will not deserialize from sc-config's JSON value, change that newtype so it accepts the parsed value. That is still not a new crate.

d-1 does not read the beads files. d-1's scaffold file remains `config/default.json`, and that file does not name `widgets.db`.

### Sync behavior that must keep working

One built-in run: `TickLease`, drain, every configured scope, post-sync hook protocol `bd-cache.run.v1`, then the reply (`bd_cache_sync::run_builtin`, `REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0727`). The backend is only `sc-beads` / `sc-bd-cli` (`REQ-BDC-0006`). Unit tests use a fake `bd` (`NFR-BDC-0005`). `bdc cache cron run`, `bdc cache tick`, and the later Python `Cache.tick()` are entry points to that same run. In this phase the CLI entry points call the daemon, which holds `Cron<SharedDb>`.

This phase's cron and sync work calls Rust only. The built-in run stays `bd_cache_sync::run_builtin`. Current hook tests, including Python-hook tests, come over with that code. Do not delete them, and do not add Monty hook behavior. The generated daemon already registers `MontyInvoker` in `designed/crates/daemon/src/cron.rs`. Leave that registration. Do not build product behavior on it. If a later change must call something other than Rust, use Monty rather than Python.

## Boundary map

No boundary manifest is declared for this repo (`.claude/project/quality-policy.md`). Crate edges today are the table in `docs/architecture.md`. The generate tree adds scaffold manifests under `designed/boundaries/`. d-1 copies those to `app/boundaries/`. They describe the generated application. They are not a new CI gate.

Sprints are cut from this map. The user locked three sprints and width 1, so the cut is one track of three waves, not a contract sprint plus parallel layer sprints.

| Boundary | Contract this phase changes | Edges that matter | Who writes it |
|---|---|---|---|
| Generated app workspace | Does not exist on `develop`. Import `designed/` as `app/`, a second Cargo workspace. | Registry `sc-cron` 0.5.0. Not a member of the root workspace. Does not member root `sc-cron` 0.2.0. | d-1 creates it |
| `BOUNDARY-bd-cache-schema`, `BOUNDARY-bd-cache-store-sqlite` | Widget `EngineStore` and the `widgets` table are removed. The product replacement is v3 DDL, the additive extensions, and `sc_cron_schedules`, applied with `SharedDb::apply_schema`. | Schema has no crate dependencies. Store depends on schema. The daemon applies SQL. Finished store package name is `bd-cache-store`. | d-1 removes the widget example and quarantines the pairing test. d-2 writes the product schema and store. |
| `BOUNDARY-bd-cache-daemon` | One `SharedDb`. `MontyInvoker` stays registered. The sync job is added after `bd-cache-sync` can be path-depended. Contract routes are HTTP. Finished path `crates/bd-cache-daemon`. | Scaffold depends on service and types. d-2 adds path deps on `bd-cache`, `bd-cache-model`, `bd-cache-sync`, `sc-beads`, `sc-bd-cli`. No `bd-cache-store`. No root `sc-cron`. CLI is the only scaffold dependent. | d-1 the scaffold daemon, d-2 `sync_job.rs`, d-3 `bdc.rs` and the fold |
| `bd-cache-sync` (existing crate) | `run_builtin` callable on default features. The daemon's graph drops `bd-cache-store` and path `sc-cron` 0.2.0. `compose` stays out of that graph. | Daemon path-depends on this crate only after that edit. | d-2 |
| `BOUNDARY-bd-cache-cli` | Widget commands removed. The current contract command set talks HTTP to the daemon and does not open SQLite. Command names and the envelope stay. | Allowed scaffold dependency is the daemon, not the store. | d-1 removes widget commands. d-3 ports the current CLI onto that transport. |
| `BOUNDARY-bd-cache-service`, `BOUNDARY-bd-cache-types` | Widget types and widget service calls removed so `app/` builds. | Service depends on schema and store. Types depend on nothing. | d-1 |
| Beads files via sc-config | `FileSource` on `Layers`, feature `toml`. Not `sc_config::load`. Not `load_repo_config`. | Daemon only. | d-2 |
| Root workspace registry | One workspace. Local `crates/sc-cron` deleted. Dependency is crates.io `sc-cron` 0.5.0. `app/` deleted. `bd-cache-daemon` added. | Shared `Cargo.toml` / `Cargo.lock`. | d-3 |
| `bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, `sc-bd-cli` | Unchanged behavior. Path-linked from `app/` during d-1 and d-2. | Existing `docs/architecture.md` edges. | No edit in d-1 or d-2. d-3 owns the paths so the fold cannot invent another package name. |
| `bd-cache-py` | Stays `crates/bd-cache-py`. This phase does not publish a replacement wheel, and the wheel must not open the daemon's file. | Unchanged. | d-3 owns the path. It does not implement the wheel. |

## Wave table

One track. Authoritative `owned_paths` are the sprint docs. This table is the schedule.

| Track | Wave | Sprint | closure_type | target_boundary | must_follow |
|---|---|---|---|---|---|
| scaffold | 1 | [d-1](sprint-d-1-scaffold.md) | integration | generated application workspace | — |
| schema-sync | 2 | [d-2](sprint-d-2-schema-sync.md) | integration | SharedDb v3 schema and the sync job | d-1 |
| cli | 3 | [d-3](sprint-d-3-cli.md) | integration | contract CLI over the daemon, then the `crates/` fold | d-2 |

**Sprint count: 3. Critical path: 3** (`d-1 → d-2 → d-3`). **Width: 1.** Same-wave `owned_paths` do not intersect, because each wave has one sprint. There is no `parallel_safe` edge.

`must_follow` trigger: the parent branch is pushed (not QA). Merge parent into child before every dev and fix round. The parent PR merges first.

d-2 consumes d-1's imported `app/` workspace: one `SharedDb`, `sc_cron_schedules` created, scaffold `sc_config::load`, the widget example gone, and `architecture_lists_adr_run_0305_once` quarantined. That tree is not a signature that can move to a contract sprint. Adding one would make a fourth sprint.

d-3 consumes d-2's daemon: v3 schema on `SharedDb`, the explicit `sc_cron_schedule` migration, `bd_cache_sync::run_builtin` on default features with no `bd-cache-store` and no root `sc-cron` in the daemon graph, and the beads `FileSource` layers. The CLI acceptance runs that daemon. A contract sprint in front of d-3 would lengthen the path.

## Vertical rationales

These are why the three sprints stay multi-boundary. They are not a reason to add a sprint.

- d-1: the generated application boundary does not exist yet. This sprint creates `app/` and removes the widget example that is threaded through the scaffold crates. Later sprints use that workspace.
- d-2: the current store body and its tests move onto the scaffold `SharedDb` in one commit, schedule rows move onto the scaffold table `sc_cron_schedules`, and `bd-cache-sync` must drop the old store and the root scheduler from the daemon's graph before the daemon path-depends on it. The v3 DDL does not change.
- d-3: the contract CLI is the composition root over the daemon. The fold into `crates/` is the same sprint, because the root workspace cannot member a crate named `sc-cron` and also depend on registry `sc-cron` 0.5.0, and `app/` is deleted only after the public crates are in `crates/`.

## Owned paths

Sprint-doc `owned_paths` are the authoritative globs. Comments are not exclusions. d-1 does not create `app/crates/cli/src/bdc.rs` or `app/crates/daemon/src/bdc.rs`. d-3 creates those files. d-2 creates `app/crates/daemon/src/sync_job.rs`. d-2 does not add a replacement golden. The current store and sync tests move with the port.

`bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, and `sc-bd-cli` are path dependencies of `app/` during d-1 and d-2 and are not edited then. `bd-cache-store` is not a dependency of `app/`. Root `crates/sc-cron` is not a member of the app workspace, so the app resolves registry `sc-cron` 0.5.0 while the root workspace still members local `sc-cron` 0.2.0. d-2 does not delete `bd-cache-store`, root `sc-cron`, `bd-cache-cli`, or `bd-cache-py`. d-3 replaces the `bd-cache-store` body with the generated store role, adds `crates/bd-cache-daemon`, deletes `app/` and local `crates/sc-cron`, and does not edit `crates/bd-cache-sync/**` (d-2 already landed that edit).

Schema and service code from the scaffold lands inside the named public crates. The fold does not add a package name outside `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `bd-cache-daemon`, `sc-beads`, and `sc-bd-cli`.

### Paths two sprints both edit

These globs intersect across waves. They do not intersect inside a wave. Splitting them onto one owner would move the widget removal out of d-1, or the v3 schema, the sync registration, or the contract CLI out of the sprint the user assigned. A further sprint for the second edit would lengthen `d-1 → d-2 → d-3`. The `must_follow` artifact above is the consumed workspace or daemon, not "both sprints edit the file."

| Path | First edit | Second edit |
|---|---|---|
| `app/crates/schema/**`, `app/crates/store-sqlite/**` | d-1 removes the widget example and quarantines `architecture_lists_adr_run_0305_once` | d-2 ports the current store body and its tests onto `SharedDb` |
| `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, `app/crates/daemon/src/cron.rs` | d-1 removes widget routes and leaves `MontyInvoker` registered | d-2 path-depends on the edited `bd-cache-sync` and registers the sync job |
| `app/crates/cli/src/lib.rs`, `app/crates/cli/src/main.rs` | d-1 removes widget CLI commands | d-3 ports the current CLI so it talks to the daemon. Command names, envelope, and the contract stay |
| `docs/architecture.md` | d-2 amends `ADR-BDC-0014` and the database-owner rows | d-3 adds the `bd-cache-daemon` crate-layout row and the per-crate index link |

## Requirement ownership

No new requirement ids. Each sprint's `constrained_by` list is the register it must not break. Phase D does not implement the Python or release ids.

The sprint doc `requirements` list is authoritative. `owns` stays empty: Phase D re-proves existing ids on the new file and does not take the requirement text from its original sprint. `constrained_by` is that register. ADRs stay in `adrs`, not in `constrained_by`.

| Sprint | What it proves | Constrained by |
|---|---|---|
| d-1 | the scaffold opens one `SharedDb`, creates `sc_cron_schedules`, loads scaffold config, the CLI does not open SQLite, the widget example is gone, and the pairing test no longer reads the host architecture doc | none. It must not implement `REQ-BDC-0107` or `REQ-BDC-0720`. Governed by `ADR-RUN-0201` and `ADR-RUN-0204`. |
| d-2 | v3 identity, extensions, migration, one sync run, beads files read through sc-config, and `bd-cache-sync` editable so the daemon graph excludes `bd-cache-store` and root `sc-cron` | `REQ-BDC-0006`, `REQ-BDC-0103`, `REQ-BDC-0104`, `REQ-BDC-0107`, `REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0723`, `REQ-BDC-0724`, `REQ-BDC-0727`, `REQ-BDC-0810`, `NFR-BDC-0005`, `NFR-BDC-0007`. ADRs: `ADR-STORE-0001`, `ADR-STORE-0006`, `ADR-BDC-0011`, `ADR-BDC-0014` (one file; live table becomes `sc_cron_schedules`), `ADR-SYNC-0008`, `ADR-RUN-0201` |
| d-3 | contract groups, envelope, exits, daemon client, then the public crates back in `crates/` under their existing names and `app/` gone | `REQ-BDC-0801`, `REQ-BDC-0802`, `REQ-BDC-0805`, `REQ-BDC-0807`, `REQ-BDC-0810`, `NFR-BDC-0002`, `NFR-BDC-0005`. ADRs: `ADR-BDC-0009`, `ADR-BDC-0015`, `ADR-RUN-0201`, `ADR-RUN-0204` |

## Feature closure

Each phase behavior has one integration sprint. Later items have none.

| Behavior | Sprint |
|---|---|
| Scaffold opens one `SharedDb`, creates `sc_cron_schedules`, loads scaffold config, CLI does not open SQLite, widget example is gone, pairing test does not read the host architecture doc | d-1 |
| v3 file, one-file schedule migration, one built-in sync, beads files through `FileSource`, `bd-cache-sync` editable for the daemon graph | d-2 |
| Contract CLI against that daemon, then public crates in `crates/`, `app/` and local `sc-cron` gone, root workspace on crates.io `sc-cron` 0.5.0 | d-3 |
| Daemon-speaking Python wheel, release channels, MCP, auto-start, sc-publish pin bump, re-running the write benchmark | none in this phase |

`NFR-BDC-0007` still requires bundled SQLite and one connection to the cache file. The connection owner becomes `SharedDb`. The amendment in `ADR-BDC-0014` that names `CacheScheduleStore` on `bd-cache-store` is the mechanism this phase replaces; d-2 writes that down in the ADR section it owns.

## Side-by-side, then `crates/`

`app/` is a separate workspace so the new daemon can be built while `crates/` still holds the original application as a reference. That split is how registry `sc-cron` 0.5.0 and local `sc-cron` 0.2.0 can both exist during d-1 and d-2.

d-3 is finished only when the public crates are in `crates/` under these names:

| Crate | Finished path |
|---|---|
| `bd-cache` | `crates/bd-cache` |
| `bd-cache-api` | `crates/bd-cache-api` |
| `bd-cache-cli` | `crates/bd-cache-cli` (bins `bd-cache` and `bdc`) |
| `bd-cache-model` | `crates/bd-cache-model` |
| `bd-cache-store` | `crates/bd-cache-store` (the `SharedDb` store; the generated `store-sqlite` role takes this name) |
| `bd-cache-sync` | `crates/bd-cache-sync` |
| `bd-cache-py` | `crates/bd-cache-py` |
| `bd-cache-daemon` | `crates/bd-cache-daemon` (new; the scaffold daemon) |
| `sc-beads` | `crates/sc-beads` |
| `sc-bd-cli` | `crates/sc-bd-cli` |

Schema and service code that the scaffold split out lands inside those crates. The fold does not add a package name outside that list. `app/` is deleted. Local `crates/sc-cron` is deleted in the same step, and the root workspace depends on crates.io `sc-cron` 0.5.0. One workspace, one crate named `sc-cron`, and it is the registry crate.

d-2 ports the current `bd-cache-store` body and its tests onto the scaffold `SharedDb` while `crates/bd-cache-store` is still the reference. The v3 DDL and extension tables stay byte for byte.

## Explicitly later

These stay obligations. This phase must not claim they already passed on the new file.

- A daemon-speaking Python wheel: 0.1 verbs, 0.2 methods (`REQ-BDC-0812`), `CacheError`, and one connection per process (`STORE_IN_USE`). `Cache.tick()` must eventually run the same built-in sync. The crate stays `crates/bd-cache-py`. This phase does not publish the replacement wheel, and that wheel must not open the daemon's file. If a later change must call something other than Rust, use Monty rather than Python.
- sc-publish pin bump and any kit change. `designed/` has no sc-publish install and no release workflow. The pin on `develop` is already `d6e87c2`. It is not a Phase D scaffold task.
- Release channels (`REQ-BDC-0813`).
- Daemon extras: MCP, auto-start (`ADR-RUN-0204`), and the Phase C readiness/daemon design. Widget routes are not deferred product behavior. d-1 removes them with the widget table and `widgets.db`.
- Re-running the write-channel campaign on the published `0.5.0` bits. The scratch scaffold was not benchmarked. The recorded 159,790 rows/s figure stays the `48f8ed02` campaign.

## Phase C

Abandoned, and not a source of decisions: `db=none`, keeping `bd-cache-store` as the SQL owner, sc-runtime tag `v0.1.1` (`5af24c862fe7ed8dae8710b7bd64a84a29506b51`), and rusqlite 0.39. `ADR-BDC-0016` is Proposed and is not binding.
