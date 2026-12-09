# Designed scaffold assessment

Date: 2026-12-08. Destination: `designed/` in the scratch worktree `scratch/phase-d-scaffold`. The existing `scaffold/` tree was not modified. No commit and no push. `/Users/randlee/github/beads-cache` (develop) and the sc-runtime working tree (`plan/phase-d`) were not edited. Phase D plan docs were read and not edited.

Tag `v0.5.0` was not a usable local object before this run (`git rev-parse v0.5.0` failed). `git -C /Users/randlee/github/sc-runtime fetch --tags` created it. After the fetch the local branch was still `plan/phase-d`. The fetch also moved remote-tracking refs, including `origin/plan/phase-d`, so that local branch now reports behind its upstream. The worktree files on `plan/phase-d` were not checked out or changed.

The generator was run from a detached worktree, not from the user's checkout:

```text
git -C /Users/randlee/github/sc-runtime worktree add --detach /tmp/sc-runtime-v0.5.0 v0.5.0
# HEAD 7fbfe33789d476da2d121e41aee1a25824085273
# Merge pull request #346 from randlee/release/0.5.0
```

## 1. Process

Answers file `/tmp/bd-cache-answers.json`:

```json
{
  "project_name": "bd-cache",
  "db": "sqlite",
  "cron": true,
  "mcp": false,
  "licence": "MIT"
}
```

`just --dry-run` expanded the recipe to `python3 scripts/new_project.py <dest> --var-file <answers> --release`. That is the documented non-interactive release path (`docs/generation.md` at `v0.5.0`: `just new <dest> --var-file`, plus `--release` or `SC_RUNTIME_RELEASE=1`).

Exact command, exit 1:

```text
cd /tmp/sc-runtime-v0.5.0 && just new /Users/randlee/github/beads-cache-worktrees/scratch/phase-d-scaffold/designed --var-file /tmp/bd-cache-answers.json --release
```

| Step | Result |
|---|---|
| Mode | Release. `--release` was passed. `SC_RUNTIME_RELEASE` was not required. |
| Driver | `scripts/new_project.py` from tag `v0.5.0` via `just new`. Not raw `cargo generate --define`. |
| Tools present | `just` 1.58.0, `sc-compose` on PATH, `cargo-generate` 0.25.1, `jsonschema` 4.26.0 on the `python3` that `just` invoked. |
| Validation | `cron=true` was accepted. The pipeline created `designed/` and ran `cargo generate`, `sc-compose`, `just setup`, and `just lint` before tests. Success output is swallowed; the failure code names the first failed step. |
| `just test` | Failed. `GEN.STEP_FAILED step is test`. `just` recipe `test` exited 5. The shell exited 1. `build-cli` and `build-daemon` did not run. |
| `[patch.crates-io]` | Absent from `designed/Cargo.toml` and from a search of `designed/`. |
| Agent docs | `AGENTS.md` and `CLAUDE.md` are rendered. No `AGENTS.md.j2` or `CLAUDE.md.j2` remains. |

`cargo check` after that failure, exit 0, 14.97s, no `CARGO_BUILD_BUILD_DIR`:

```text
cd designed && cargo check --workspace --locked --offline
Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.97s
cargo_check_exit=0
```

The external build directory was writable. `touch` on `/Volumes/Extreme Pro/cargo-targets` exited 0. The failed `cargo test` wrote to `/Volumes/Extreme Pro/cargo-targets/9d/519ccc87f001fe/`. This run did not need `CARGO_BUILD_BUILD_DIR`.

`cargo metadata --manifest-path designed/Cargo.toml --locked` exited 0. Resolved registry versions (`source = registry+https://github.com/rust-lang/crates.io-index` in `designed/Cargo.lock`):

| Crate | Version |
|---|---|
| sc-runtime | 0.5.0 |
| sc-runtime-db-sqlite | 0.5.0 |
| sc-storage | 0.5.0 |
| sc-cron | 0.5.0 |
| sc-config | 0.5.0 |
| sc-command | 0.5.0 |
| sc-transport | 0.5.0 |
| sc-invoke | 0.5.0 |
| monty-invoke | 0.5.0 |
| monty-types | 1.6.0 |
| rusqlite | 0.43.0 |
| libsqlite3-sys | 0.40.0 |

At tag `v0.5.0`, `crates/sc-runtime-db-sqlite/Cargo.toml` depends on `rusqlite` 0.43 with `default-features = false` and features `bundled`, `hooks`, `cache`. The lock's `rusqlite` 0.43.0 is that crate.

`cargo tree -p bd-cache-cli --manifest-path designed/Cargo.toml -e normal` exited 0. Direct dependencies are `bd-cache-types`, `clap`, `sc-command` 0.5.0, `sc-config` 0.5.0, `sc-transport` 0.5.0, `serde`, `serde_json`, and `tokio`. That normal tree has no `rusqlite`, `sqlx`, `sc-runtime-db-sqlite`, or `bd-cache-store`.

## 2. Bugs in the scaffolding tools

### Documentation bug: four keys versus `cron`

`docs/generation.md` at both `51e7fb42` and `v0.5.0` says:

> `wizard/answers.schema.json` is schema version 2. The answers object stays four keys: `project_name`, `db`, `mcp`, and `licence`.

The schema at `v0.5.0` (`wizard/answers.schema.json`) has `additionalProperties: false`, `x-schema-version` 2, and a fifth property `cron` (`boolean`, default `false`). `template/cargo-generate.toml` has `[placeholders.cron]` default `false`. `scripts/new_project.py` reads `answers.get("cron")` and refuses cron unless `db` is `sqlite`, `sqlite-postgres`, or `sqlite-mysql`, using code `GEN.SCHEMA_INVALID` and cause `cron is stored in the application's SQLite database`.

This run sent `cron=true` with `db=sqlite`. Validation passed and generation ran. The generator matches the schema. The four-key paragraph does not.

The extra cron-versus-db check is not in the JSON schema. This run did not hit it. A `cron=true` file with `db=postgres` would be schema-valid and then fail with `GEN.SCHEMA_INVALID`, whose inventory text says the answers failed `wizard/answers.schema.json`.

### Generator/template bug: `just test` reads the host repo

`just new` stopped here (shell exit 1):

```text
GEN.STEP_FAILED step is test — fix it or remove the partial destination; later steps do not run
...
thread 'architecture_lists_adr_run_0305_once' (7821313) panicked at crates/schema/tests/pairing.rs:201:5:
assertion `left == right` failed
  left: 0
 right: 1
...
error: test failed, to rerun pass `-p bd-cache-schema --test pairing`
error: recipe `test` failed on line 18 with exit code 5
error: recipe `new` failed on line 55 with exit code 1
```

`designed/crates/schema/tests/pairing.rs` (`architecture_lists_adr_run_0305_once`) joins `CARGO_MANIFEST_DIR` with `../../../docs/architecture.md` and returns immediately when that path is not a file. From `template/crates/schema` inside sc-runtime, that path is sc-runtime's own `docs/architecture.md`. From `designed/crates/schema`, the same relative path is the scratch worktree's `docs/architecture.md`. That file exists and has no heading `## ADR-RUN-0305:` (search count 0). The assertion wants 1.

`just new` did not refuse the destination. `designed/` did not exist; there was no `GEN.DEST_CONFLICT`. The copy of the in-tree template test is what failed, and only because the destination sits inside a repository that has `docs/architecture.md`. The same relative path from the plan's intended `app/crates/schema` is also the beads-cache `docs/architecture.md`. The test is present at the plan pin `51e7fb42` as well as at `v0.5.0`.

Other pairing tests that look outside the crate (`workspace_manifests_match_except_the_checkout_exclude`) return when `workspace.template.toml` is absent, so they passed.

### What this run did not do

These are real differences between the driver and plain `cargo generate`. This release run followed the driver.

- Unrendered `AGENTS.md.j2` / `CLAUDE.md.j2`. `docs/generation.md` says plain `cargo generate` copies those files with Jinja still in them, and the driver renders them and deletes the `.j2` files. This run did the driver half. Rendered `AGENTS.md` begins "Editable example application. The database choice is sqlite. MCP is false." A search under `designed/` found no `.j2` files.
- `[patch.crates-io]` in release mode. `designed/Cargo.toml` has workspace dependencies at version `0.5.0` and no patch table. The lock sources are `registry+https://github.com/rust-lang/crates.io-index`.
- Destination refusal. The absent path `designed/` was accepted.

### Documentation bug, scoped: unpublished SQLite helper

`docs/development/sc-publish.md` at `v0.5.0` is release history, not something the generator copies into the app. It still says, under "Phase C all-crates 0.2.0 handoff", "the SQLite helper remains publish=false", and under "Storage foundation publication", "The SQLite helper also remained unpublished in 0.4.0." The next sentences say the 0.5.0 prep makes `sc-storage` and `sc-runtime-db-sqlite` publishable in positions 5 and 6. This lock resolved `sc-runtime-db-sqlite` 0.5.0 from crates.io. The unpublished sentences describe 0.4.0 and Phase C. They are not the status of the crate this generate linked.

### Example content the generator keeps on purpose

Not a failed render. The template is an example application, and `mcp=false` only drops MCP files (`template/cargo-generate.toml` ignores `crates/daemon/src/mcp.rs` and `crates/cli/tests/widget_mcp.rs`). It leaves:

- `config/default.json` key `"database": "widgets.db"`. The project name is not substituted into that string.
- Widget CLI commands in `crates/cli/src/lib.rs` (`widget create`, `widget get`, and, because default features are `general-db` and `cron`, `widget delete` and `delete row`).
- `CREATE TABLE IF NOT EXISTS widgets` in `crates/store-sqlite/src/lib.rs`.
- `crates/cli/tests/widget.rs` line `include!("open/sqlite.rs")`, and `crates/cli/tests/open/sqlite.rs` calling `service::Stores::open(dir.path().join("widgets.db"))`. The widget integration test `create_and_get_match_across_rest_and_cli` passed, so that open ran.

`general-db` is a Cargo feature default, not an answers key. `mcp=false` did not turn it off.

### Template versus schema

| Source | What it says |
|---|---|
| `docs/generation.md` | Four answer keys. No `cron`. |
| `wizard/answers.schema.json` | Five properties, including `cron`, `additionalProperties: false`. |
| `template/cargo-generate.toml` | Placeholders `db`, `mcp`, `cron`, `licence`. `project_name` is `--name`. |
| `template/config/cron.schema.json` | On `[template] ignore`. The generated project does not contain it. The live SQL is the string in `crates/daemon/src/cron.rs`. |
| `pairing.rs` architecture test | Assumes the crate still lives three directories under the sc-runtime checkout. |

The cron SQL the generator actually emits is one statement:

```sql
CREATE TABLE IF NOT EXISTS sc_cron_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    body TEXT NOT NULL
);
```

That matches the phase-h table the plan already quotes. It is not `sc_cron_schedule`.

## 3. Gaps

For each row: what `designed/` contains, what beads-cache on develop must keep, and the smallest change. "Scaffold fix" means a change in sc-runtime's template or docs. "beads-cache port" means work in the application after a generate. Nothing here was ported.

### v3 schema, `user_version` 3, one file

- Generated: `crates/store-sqlite` creates `widgets`. `crates/daemon/src/cron.rs` runs `SharedDb::apply_schema` with the `sc_cron_schedules` statement above. No `meta`, `beads`, `edges`, `journal`, `sync_state`, extension tables, or `PRAGMA user_version`. `apply_schema` at tag `v0.5.0` (`crates/sc-runtime-db-sqlite/src/shared_db.rs`) runs `Connection::execute_batch`, so a multi-statement string is a legal batch.
- Needed: `V3_SCHEMA`, `EXTENSION_TABLES`, `EXTENSION_COLUMNS`, `EXTENSION_INDEXES` from `crates/bd-cache-store/src/schema.rs` (`SCHEMA_VERSION = 3`). Open sets `user_version` to 3 only when it is 0, and leaves any other value unchanged (`crates/bd-cache-store/src/store.rs`). One `SharedDb` on one path. `meta` still stores `dolt_database` and `project_id`.
- Smallest change: beads-cache port. Replace the widget SQL in the copied `schema` and `store-sqlite` crates with those statements, applied through `apply_schema`. Do not link `bd-cache-store`. The v3 text can move as SQL. The rusqlite open, `ensure`-style column probes, and index-hint fallbacks in `store.rs` cannot.

### `sc_cron_schedule` versus `sc_cron_schedules`

- Generated: `sc_cron_schedules (id, name, body)` in `crates/daemon/src/cron.rs`. Body is phase-h `Schedule` JSON. Registry `sc-cron` 0.5.0 does not depend on `rusqlite`.
- Needed: today's file has `sc_cron_schedule` (generation, name, expr, timeout_ms, jitter_ms, payload, next_run_at, enabled, ended_at, stop_reason) created by `bd-cache-store/src/schema.rs`, versioned by `meta.sc_cron_schedule_version` = `sc_cron::SCHEMA_VERSION` (2), never by `user_version`. Names in use are `bd-cache.sync.builtin` and `bd-cache.sync.python`. Root `crates/sc-cron/src/sqlite.rs` is a different opener: on `user_version` 0 it refuses a file that already has tables, and it sets `user_version` to 2.
- Smallest change: beads-cache port. New daemon migration in the same file, as the plan describes. Do not call root `sc-cron`'s schema installer on the cache file. A scaffold fix is not required for the table shape; the generated statement is already the target table.

### Sync job

- Generated: `cron.rs` registers `ProcessInvoker`, `PythonInvoker`, and `MontyInvoker` on `Cron<SharedDb>`. HTTP routes are cron add/list/remove/enable/disable/trigger. There is no beads sync job.
- Needed: one built-in run: `TickLease`, drain, every scope, post-sync hook protocol `bd-cache.run.v1`, reply. Implementation today is `bd_cache_sync::run_builtin` in `crates/bd-cache-sync/src/run.rs`. That function is generic over `CacheStore + DrainLock + CacheBackend` and its body does not name `sc_cron`. The crate does not export it unless feature `testing` is on (`lib.rs`, `#[cfg(feature = "testing")]`). The crate's own comment says no dependent turns that feature on. Normal dependents get `compose`, which builds `SqliteStore` + `FlockDrainLock` and the old schedule table.
- `bd-cache-sync/Cargo.toml` also depends on `bd-cache-store` and workspace `sc-cron` (path, version 0.2.0, rusqlite). A path dependency from `designed/` pulls both into the app graph: package name `sc-cron` collides with registry `sc-cron` 0.5.0, and rusqlite 0.41 collides with 0.43.
- `sc-beads` and `sc-bd-cli` do not open the cache file. Their manifests depend on serde, tracing, and (for `sc-bd-cli`) `libc` / `windows-sys`. They can be path dependencies.
- `bd-cache`, `bd-cache-model`, and `bd-cache-api` do not depend on rusqlite. `CacheStore` lives in `bd-cache-model`. Those three can be path dependencies. The store operations the sync needs are implemented only on `SqliteStore` in `bd-cache-store`.
- Smallest change: beads-cache port, and it requires an edit the current plan forbids. Expose a run entry that does not depend on `bd-cache-store` or root `sc-cron`, then implement `CacheStore` and `DrainLock` on the daemon's `SharedDb` and register one application invoker beside the three example invokers. Calling `compose` or turning on `testing` keeps the old opener.

### `bdc` contract versus the generated CLI

- Generated: binary `bd-cache` from package `bd-cache-cli`. Commands are `daemon start`, `widget`, `delete` (general-db), and `cron`. Transport is `sc_transport::Client` HTTP. `execute` prints a JSON envelope only when `--json` is set; otherwise success prints nothing and a transport failure prints `error.to_string()`. Failed transport, including `DAEMON.NOT_RUNNING`, returns `ExitCode::from(1)` (`crates/cli/src/lib.rs`, `transport_report`). Usage returns exit 2. The normal dependency tree does not open SQLite. The CLI test binary does: `widget.rs` includes `open/sqlite.rs` and passes `open_temp` to `DaemonFixture` as `.stores(...)`.
- Needed: `docs/bd-cache-cli/contract.md` (contract 0.2.0). Two groups, beads and cache, including `cache cron run`, `cache tick`, `cache schedule`, `cache sync`, `cache scopes`. One JSON envelope on stdout by default. Exits 0, 2, and 3 (and 128+N on signal). `DAEMON.NOT_RUNNING` is that envelope with a contract failure exit. The daemon owns the file. Binaries `bd-cache` and `bdc`.
- Smallest change: beads-cache port in the generated CLI and daemon route modules. The HTTP client and the `DAEMON.NOT_RUNNING` code mapping can stay. Widget commands, text default, exit 1, and the test open of `widgets.db` have to go. A scaffold fix would be deleting the widget example before consumers copy it; the product contract still has to be written on top.

### Config

- Generated: `sc_config::load::<daemon::AppConfig>` in `crates/daemon/src/main.rs` and `sc_config::load` in the CLI. File is `config/default.json` (`database`, `logging`, `cron.max_schedule_rows`, `cron.environment`). Optional `local.json` and an env prefix are the scaffold loader's other layers. There is no `.beads/` read.
- Needed: `.beads/bd-cache.toml` (missing file is valid; this develop checkout has no such file) and `.beads/metadata.json` (`dolt_database`, `project_id`). Loader today is `crates/bd-cache-store/src/location.rs` (`REPO_CONFIG_FILE`, `CacheLocation::resolve`) over `bd-cache-model::RepoConfig`. A `bd` key in the toml stays ignored. `docs/bd-cache-cli/contract.md` says bdc applies `BD_CACHE__*` itself and does not call `sc_config::load` for that file.
- Smallest change: beads-cache port. Keep `sc_config::load` for process config. Keep a separate read of the beads files, using the model types, from the daemon. Do not point `sc_config::load` at `.beads/bd-cache.toml`. Rename or replace `widgets.db` when the daemon learns the real cache path (`cache_path` or `.bd-cache/<dolt_database>.bd-cache.sqlite3`).

### rusqlite and sc-cron versions

- Generated: rusqlite 0.43.0, libsqlite3-sys 0.40.0, registry `sc-cron` 0.5.0, bundled through `sc-runtime-db-sqlite`. Separate Cargo workspace (`designed/Cargo.toml` `[workspace] members = ["crates/*"]`).
- Needed for the old process: root `Cargo.toml` `rusqlite` 0.41 with `features = ["bundled"]`, and path member `crates/sc-cron` at workspace version 0.2.0. Those stay so `bd-cache-store`, `bd-cache-cli`, and `bd-cache-py` still build. They must not join the generated package graph.
- Smallest change: keep two workspaces, which the generate already does. The port must not path-depend root `sc-cron` or `bd-cache-store`. No scaffold version change is required.

### Python `bd-cache-rs`

- Generated: nothing. No PyO3 crate, no `Cache.tick`.
- Needed, and explicitly not this phase: `crates/bd-cache-py` (`cdylib` `bd_cache_rs`) depends on `bd-cache-store` and `bd-cache-sync`. It still owes the 0.1 verbs, 0.2 methods, `CacheError`, one connection per process (`STORE_IN_USE`), and `Cache.tick()` on the same built-in run. The wheel must not be composed into this daemon and must not open the daemon's file.
- Smallest change: leave the crate on the root workspace. Do not mark those obligations done because the Rust daemon gained a cron table. No scaffold fix.

### What the daemon can call with little change

| Crate | Call from `designed/`? |
|---|---|
| `sc-beads`, `sc-bd-cli` | Yes. Path deps. They speak bd, not the cache file. |
| `bd-cache`, `bd-cache-model`, `bd-cache-api` | Yes. Path deps. Traits, config types, request decode. No rusqlite. |
| `bd-cache-sync::run_builtin`, `TickLease` | No, not on the default features. Behind `testing`. The crate's dependencies still pull `bd-cache-store` and root `sc-cron`. |
| `bd-cache-sync::compose` | No. It opens `SqliteStore`. |
| `bd-cache-store`, root `sc-cron`, `bd-cache-cli` | No. They open rusqlite themselves, and the scheduler crate owns a different table and a different `user_version`. |
| `bd-cache-py` | No. Same opener, and this phase does not port it. |

## 4. Impact on the Phase D plan

Read-only sources: `docs/plans/phase-d/intent.md`, `phase-d-plan.md`, `sprint-d-1-scaffold.md`, `sprint-d-2-schema-sync.md`, `sprint-d-3-cli.md` on `plan/phase-d`. Checks below are against `designed/` as generated, not against a finished sprint.

### What the plan already got right

- Answers `project_name=bd-cache`, `db=sqlite`, `cron=true`, `mcp=false`, `licence=MIT`. `cron` defaults to false, so the file must set it. The plan already says `docs/generation.md` lists four keys and the schema includes `cron`. This run confirmed both.
- Dependency mode crates.io 0.5.0 and no `[patch.crates-io]`. This release run produced that lock.
- Separate workspace, because root rusqlite 0.41 and path `sc-cron` 0.2.0 cannot share a package graph with registry `sc-cron` 0.5.0 and rusqlite 0.43.0.
- Live table is `sc_cron_schedules (id, name, body)`. The generated `cron.rs` string matches the plan's SQL. Old `sc_cron_schedule` stays the pre-migration picture.
- Daemon is the product opener. The generated CLI's normal tree does not link SQLite. `.beads/bd-cache.toml` and `metadata.json` stay off `sc_config::load`.
- Widget routes are example, not product. Python, MCP, and auto-start stay out of the phase.
- `cargo check` of a v0.5.0 sqlite+cron tree can pass. It passed here too. The earlier `scaffold/` evidence was a different command (raw `cargo generate`).

### What is now wrong, or too coarse

- The plan names one pin, commit `51e7fb42a71c78c50bccd66e5184925403656402`, and also "published tag `v0.5.0`". Those are not the same commit. `51e7fb42` is an ancestor ("Merge pull request #330"). Tag `v0.5.0` is `7fbfe337` ("Merge pull request #346"), 39 commits later. This designed run used the tag. The architecture-test bug exists at both commits. Release-only commits between them (publish kit, PyPI channel, benchmark selector, crate READMEs) are on the tag and not on the pin.
- "`just new` from a local checkout is not required" matches a raw `cargo generate` flow. The designed consumer command is `just new <dest> --var-file <answers> --release`. That command does not finish: `just test` exits 5, and `build-cli` / `build-daemon` never run. `cargo check` still passes. The plan's d-1 command is raw `cargo generate --git ... --tag v0.5.0`, which skips the driver. That command leaves `AGENTS.md.j2` and `CLAUDE.md.j2` unrendered (`docs/generation.md`, "Plain cargo generate"). This `just new` run rendered them.
- d-1 says the root crates are not edited, and d-2 says the daemon path-depends on `bd-cache-sync` and does not depend on `bd-cache-store` or root `sc-cron`, and calls `bd_cache_sync::run_builtin`. Today's `bd-cache-sync` Cargo.toml depends on both, and `run_builtin` is `testing`-only. Those three sentences cannot all hold.
- `docs/development/sc-publish.md` "at the old pin still says unpublished" should not be read as the 0.5.0 status. At the tag, the 0.5.0 paragraph already says the crate is publishable, and this lock resolved it.
- d-1 check 5 ("one JSON error, code `DAEMON.NOT_RUNNING`") does not match the generated default. JSON is opt-in via `--json`. The exit is 1. d-3 already says exit 1 is not the contract. d-1's check is written as if the generated CLI already emits that JSON.

### Acceptance checks against `designed/`

Sprint d-1:

| # | Against `designed/` |
|---|---|
| 1 metadata, crates.io 0.5.0, no patch, no path to root `sc-cron` | Pass. `cargo metadata --locked` exited 0. Lock versions above. No patch table. |
| 2 daemon open creates `sc_cron_schedules` and not `meta` / `beads` / `edges` / `journal` / `sync_state` | No test in the tree asserts this. The code would satisfy the table list: cron schema is only `sc_cron_schedules`; v3 DDL is absent. `widgets` is created and the check does not forbid it. |
| 3 no second database file | Not executed as that test. Open path is one configured file (`crates/daemon/src/open/sqlite/sqlite.rs`). |
| 4 `cargo tree -e normal` has no `sc-runtime-db-sqlite`, rusqlite, sqlx, or `bd-cache-store` | Pass. Command exited 0. Those names are absent from that tree. Dev-dependency `bd-cache-service` is outside `-e normal` and does open SQLite. |
| 5 CLI, no daemon, one JSON `DAEMON.NOT_RUNNING`, non-zero, daemon not spawned | Fail on a default invocation. Exit is 1, and the envelope is printed only with `--json`. `report_only_does_not_create_daemon_artifacts` passed and did not create a socket or `daemon.lock`. |
| 6 delete `config/default.json`, loader reports the scaffold file missing | Not executed (the generated file was left in place). The daemon calls `sc_config::load` and exits through `config_exit` on `ConfigError`. It does not mention `.beads/bd-cache.toml`. |
| `cargo test --manifest-path app/Cargo.toml` | Fail, once this tree is at `app/` or already at `designed/`. `architecture_lists_adr_run_0305_once` failed here with left 0, right 1. The same path escape hits `docs/architecture.md` from `app/crates/schema`. |

Sprint d-2: every acceptance check fails against this tree. There is no v3 DDL, `user_version` is not set to 3, `widgets` exists, there is no migration command, no `sync_job.rs`, and no `cargo tree` of a daemon that path-depends on `bd-cache-sync`. Linking that crate as it exists would also fail check 8 (root `sc-cron` and `bd-cache-store` would appear).

Sprint d-3: every acceptance check fails against this tree. The normal CLI tree still passes check 1. Checks 2–7 need contract commands, exits 0/2/3, a d-2 daemon, and `tests/contract/**`. The tree has widget commands, exit 1, and no contract tests.

### Edits a planner should make

1. Split the pin. Record tag `v0.5.0` = `7fbfe33789d476da2d121e41aee1a25824085273` as the generate input. Keep `51e7fb42` only as the phase-h ancestor, not as the bytes `just new` ran.
2. Name the designed command in d-1: `just new <empty-dest> --var-file <answers.json> --release` from a checkout of that tag, with the answers above. Say that raw `cargo generate` leaves `AGENTS.md.j2` and `CLAUDE.md.j2`, and that this `just new` rendered them and then failed in `just test`.
3. Add a scaffold defect to d-1's risks: `crates/schema/tests/pairing.rs` `architecture_lists_adr_run_0305_once` walks out to the host `docs/architecture.md`. `cargo test` of `app/` fails until that test is removed or stopped from reading the host file. `cargo check` can still pass. Do not treat the 2026-12-08 `scaffold/` `cargo check` as evidence that `cargo test` passes.
4. Rewrite the `bd-cache-sync` ownership sentence. Either d-2 may edit `bd-cache-sync` so `run_builtin` is callable without feature `testing` and without deps on `bd-cache-store` and root `sc-cron`, or the daemon must not path-depend that crate and the run has to move. Acceptance 8 cannot pass while the crate's Cargo.toml stays as it is. State that `compose` opens `SqliteStore` and is not the daemon entry.
5. Move d-1 check 5's "one JSON error" onto the contract CLI (d-3), or spell the scaffold's actual behavior: `--json`, exit 1, code `DAEMON.NOT_RUNNING`. d-3's "do not use exit 1" stays the product rule.
6. Note that `mcp=false` does not remove widget commands, `general-db`, `widgets.db`, or `cli/tests/open/sqlite.rs`. d-1 already plans to delete widget HTTP and CLI commands and to leave the widget table until d-2. Add the test open to that delete list so "the CLI does not open SQLite" is not only the `-e normal` tree.
7. Narrow the sc-publish sentence. Tag `v0.5.0`'s `docs/development/sc-publish.md` says the 0.5.0 prep publishes `sc-runtime-db-sqlite`. This lock resolved 0.5.0 from crates.io. The unpublished wording is the 0.4.0 and Phase C history in that file.
8. Leave the Python, root `bd-cache-cli`, and root `bd-cache-store` "explicitly later" section as obligations. This generate did not satisfy them.
