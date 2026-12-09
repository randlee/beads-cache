# Phase D — scaffold beads-cache from sc-runtime v0.5.0

Status: planned. The phase decision is made: follow sc-runtime tag `v0.5.0`, not Phase C. `origin/integrate/phase-h` (`51e7fb42`) is the ancestor of that tag, not the bytes this phase generates from. This document is the sprint breakdown. It does not implement product code.

Plan branch: `plan/phase-d`, cut from `develop` at `4855f43`. Integration branch `integrate/phase-d` is cut later from `develop`. Sprint branches `sprint/d-<n>-<slug>` cut from that integration branch. This planning pass does not create or push them.

Parent epic: `bdc-vqt` (open). Child tasks: `bdc-vqt.1` (d-1), `bdc-vqt.2` (d-2, blocked by d-1), `bdc-vqt.3` (d-3, blocked by d-2). Do not close `bdc-vqt` in this pass.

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

1. Prefer Monty scripts over Python wherever a hook or cron job can be Monty. Python remains only where Monty cannot do the job. The generated daemon already registers `MontyInvoker` beside `ProcessInvoker` and `PythonInvoker`.
2. Configuration moves to sc-config. Do not keep `load_repo_config` as the long-term reader, and do not add a config crate. `sc_config::load` cannot read an optional explicit path. The beads files become `FileSource` layers.
3. The widgets table, widget CLI, and `widgets.db` are the sc-runtime example application. d-1 removes them. They are not product tables.
4. d-1 deletes or quarantines `app/crates/schema/tests/pairing.rs` `architecture_lists_adr_run_0305_once`. `cargo check` can pass while that test still reads the host `docs/architecture.md`. `cargo test` cannot.
5. d-2 edits `bd-cache-sync` before the daemon path-depends on it. `run_builtin` is behind feature `testing`. The crate depends on `bd-cache-store` and path `sc-cron` 0.2.0. Registry `sc-cron` is 0.5.0. Do not put root `sc-cron` 0.2.0 into the app workspace.
6. The generate pin is `v0.5.0` = `7fbfe337`. `51e7fb42` is only the phase-h ancestor.

sc-publish is not one of these tasks. sc-runtime `v0.5.0` vendors sc-publish `595e65ce` (PR #261). sc-publish `origin/develop` is `d6e87c2` (PR #263), two commits later: an optional preflight channel input so strict sc-compose does not fail with `ERR_VAL_UNDECLARED_TOKEN`. That fix is already merged. `designed/` does not install sc-publish and its only workflow is `ci.yml`, not a release workflow. beads-cache's pin `66d11b2e34d638f9e9239c23621744cb971cee3d` in `release/sc-publish-pin.toml` is an ancestor of `595e65ce`. A later consumer pin bump is optional if strict preflight rendering is required. This plan does not add a sprint for it and does not change the sc-publish repo.

## Decisions

### One database, phase-h schedule table

The daemon opens one cache file through `SharedDb`. `SharedDb::apply_schema` runs application SQL on the writer thread. The application owns the SQL and the `StorageRow` types. Phase-h has no migration crate and no `ensure_column`.

The live cron table is `sc_cron_schedules`:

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
- The unmigrated file picture remains `crates/bd-cache-store/tests/format_golden.rs` and `tests/fixtures/v3-schema.sql`.

`sc_cron_schedule` and `sc_cron_schedule_version=2` are the pre-migration schedule. After migration they are not a live store. New files do not create `sc_cron_schedule`.

Migration is explicit, in the same file, run by the daemon:

- Copy each `sc_cron_schedule` row into `sc_cron_schedules`. Keep the stored names `bd-cache.sync.builtin` and `bd-cache.sync.python`. Map `expr` through phase-h `CronExpr` (six or seven fields, or the `@hourly` / `@daily` / `@weekly` / `@monthly` / `@yearly` aliases). A stored expression phase-h rejects fails the migration with a typed error. It does not leave the old table serving that row.
- The built-in row's job is an application `Invoker` that runs `bd_cache_sync::run_builtin`. The consumer row prefers Monty. A stored `bd-cache.sync.python` row still migrates under that name, and its job is `PythonInvoker` only because that stored script is Python. A new consumer row is a Monty script on the registered `MontyInvoker` when Monty can run it. At most one of the built-in row and the consumer row is enabled (`REQ-BDC-0720`). Do not add a second consumer row.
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

Prefer Monty for that hook and for the optional consumer sync row. The generated daemon already registers `MontyInvoker` (`designed/crates/daemon/src/cron.rs`, beside `ProcessInvoker` and `PythonInvoker`). When the post-sync hook can be a Monty script, the daemon runs it through that invoker. sc-cron 0.5.0's `HookTarget::Monty` is in-process source that defines `cron_stop` and `cron_tick` and receives the hook object. It is not the Python child `<absolute interpreter> -I -m bd_cache_rs.run post_sync <module:function>` in `REQ-BDC-0723`.

Python remains where Monty cannot do the job. That is the isolated interpreter, `import bd_cache_rs`, and the process-group kill in `REQ-BDC-0723` and `REQ-BDC-0724`. Registering `MontyInvoker` does not satisfy those obligations, and it does not finish the wheel. The payload of a Monty post-sync hook is still `bd-cache.run.v1` (the results and errors in `REQ-BDC-0727`). The trust check, deadline, and size caps still apply to whichever invoker runs the hook.

The optional consumer row follows the same preference. Migration keeps a stored `bd-cache.sync.python` row and runs it with `PythonInvoker`. A new consumer script is Monty when it can be Monty. The Python wheel protocol (`bd_cache_rs.sync.main`, `cron.tick`, `ingest_scope`) stays explicitly later. At most one of the built-in row and the consumer row is enabled.

## Sprints and waves

| Sprint | Closure | Target | Wave | must_follow |
|---|---|---|---|---|
| [d-1](sprint-d-1-scaffold.md) | integration | sqlite, cron, config, scaffold CLI; widget example removed; no BD-CACHE tables | 1 | — |
| [d-2](sprint-d-2-schema-sync.md) | integration | BD-CACHE schema, one-file schedule migration, sync cron job | 2 | d-1 |
| [d-3](sprint-d-3-cli.md) | integration | contract CLI on the scaffold CLI, daemon HTTP only | 3 | d-2 |

Width is 1. Critical path is d-1 → d-2 → d-3. No parallel sprint.

## Owned paths

Width is 1, so later sprints follow earlier ones. d-1 and d-2 both touch `app/crates/schema/**` and `app/crates/store-sqlite/**`, in that order. d-1's only edits there are removing the widget example and quarantining `architecture_lists_adr_run_0305_once`. d-2 replaces what remains with the v3 schema and the `SharedDb` store. They are not parallel edits.

| Path | Owner |
|---|---|
| `app/Cargo.toml`, `app/Cargo.lock`, `app/config/**` | d-1 |
| `app/crates/daemon/**` except `src/sync_job.rs`, `src/bdc.rs`, `tests/cache_schema.rs`, `tests/bdc_routes.rs` | d-1 |
| `app/crates/service/**`, `app/crates/api-types/**` | d-1 |
| `app/crates/cli/**` except `src/bdc.rs` and `tests/contract/**` | d-1 |
| `app/crates/schema/**`, `app/crates/store-sqlite/**` | d-1 removes the widget example and quarantines the pairing test; d-2 owns the product schema and store |
| `app/crates/daemon/src/sync_job.rs`, `app/crates/daemon/tests/cache_schema.rs` | d-2 |
| `crates/bd-cache-sync/**` | d-2, before the daemon path-depends on it |
| `docs/architecture.md` section `ADR-BDC-0014` and the crate-layout rows for the new database owner | d-2 |
| `docs/bd-cache-store/architecture.md` migration note | d-2 |
| `app/crates/cli/src/bdc.rs`, `app/crates/cli/tests/contract/**` | d-3 |
| `app/crates/daemon/src/bdc.rs`, `app/crates/daemon/tests/bdc_routes.rs` | d-3 |
| `crates/bd-cache-cli/**`, `crates/bd-cache-store/**`, `crates/bd-cache-py/**`, `crates/bd-cache-daemon/**`, `crates/sc-cron/**`, root `Cargo.toml`, `app/**` | d-3 folds the finished public crates into `crates/` under their existing names, adds `crates/bd-cache-daemon`, removes local `sc-cron` and `app/` |

d-1 may add compile stubs at `app/crates/cli/src/bdc.rs` and `app/crates/daemon/src/bdc.rs` so the crates build. Those stubs answer no contract command. d-3 replaces them.

d-2 edits `bd-cache-sync` and copies the v3 schema text and the unmigrated golden into `app/` while the original `crates/bd-cache-store` is still the reference. d-2 does not delete `bd-cache-store`, root `sc-cron`, `bd-cache-cli`, or `bd-cache-py`. `bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, and `sc-bd-cli` are linked from `app/` by path and are not edited during d-1 and d-2. `bd-cache-store` is not a dependency of `app/`. Root `crates/sc-cron` is not a member of the app workspace, which is what makes the side-by-side build possible: the app resolves registry `sc-cron` 0.5.0 while the root workspace still members local `sc-cron` 0.2.0. d-3 replaces the bodies in `crates/` with the finished code, under the same crate names, and deletes `app/`.

## Requirement ownership

No new requirement ids. Each sprint's `constrained_by` list is the register it must not break. Phase D does not implement the Python or release ids.

| Sprint | What it proves | Constrained by |
|---|---|---|
| d-1 | the scaffold opens one `SharedDb`, creates `sc_cron_schedules`, loads scaffold config, the CLI does not open SQLite, the widget example is gone, and the pairing test no longer reads the host architecture doc | `ADR-RUN-0201`; do not implement `REQ-BDC-0107` or `REQ-BDC-0720` here |
| d-2 | v3 identity, extensions, migration, one sync run, beads files read through sc-config, and `bd-cache-sync` editable so the daemon graph excludes `bd-cache-store` and root `sc-cron` | `REQ-BDC-0006`, `REQ-BDC-0103`, `REQ-BDC-0104`, `REQ-BDC-0107`, `REQ-BDC-0720`, `REQ-BDC-0722`, `REQ-BDC-0723`, `REQ-BDC-0727`, `NFR-BDC-0005`, `NFR-BDC-0007`; `ADR-STORE-0001`, `ADR-STORE-0006`, `ADR-BDC-0011`, `ADR-BDC-0014` (one file; live table becomes `sc_cron_schedules`), `ADR-SYNC-0008` |
| d-3 | contract groups, envelope, exits, daemon client, then the public crates back in `crates/` under their existing names and `app/` gone | `REQ-BDC-0801`, `REQ-BDC-0802`, `REQ-BDC-0803`, `REQ-BDC-0805`, `REQ-BDC-0810`, `NFR-BDC-0002`; `ADR-BDC-0009`, `ADR-BDC-0015`, `ADR-RUN-0201` |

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

Schema and service code that the scaffold split out lands inside those crates, or in a new `crates/` member whose package name is the beads-cache name it ships as. `app/` is deleted. Local `crates/sc-cron` is deleted in the same step, and the root workspace depends on crates.io `sc-cron` 0.5.0. One workspace, one crate named `sc-cron`, and it is the registry crate.

d-2 copies `V3_SCHEMA` and the unmigrated golden into `app/` while `crates/bd-cache-store` is still the reference.

## Explicitly later

These stay obligations. This phase must not claim they already passed on the new file.

- A daemon-speaking Python wheel: 0.1 verbs, 0.2 methods (`REQ-BDC-0812`), `CacheError`, and one connection per process (`STORE_IN_USE`). `Cache.tick()` must eventually run the same built-in sync. The crate stays `crates/bd-cache-py`. This phase does not publish the replacement wheel, and that wheel must not open the daemon's file. A stored Python hook still runs through `PythonInvoker` when Monty cannot do that job.
- sc-publish pin bump and any kit change. `designed/` has no sc-publish install and no release workflow. The pin on `develop` is already `d6e87c2`. It is not a Phase D scaffold task.
- Release channels (`REQ-BDC-0813`).
- Daemon extras: MCP, auto-start (`ADR-RUN-0204`), and the Phase C readiness/daemon design. Widget routes are not deferred product behavior. d-1 removes them with the widget table and `widgets.db`.
- Re-running the write-channel campaign on the published `0.5.0` bits. The scratch scaffold was not benchmarked. The recorded 159,790 rows/s figure stays the `48f8ed02` campaign.

## Phase C

Abandoned, and not a source of decisions: `db=none`, keeping `bd-cache-store` as the SQL owner, sc-runtime tag `v0.1.1` (`5af24c862fe7ed8dae8710b7bd64a84a29506b51`), and rusqlite 0.39. `ADR-BDC-0016` is Proposed and is not binding.
