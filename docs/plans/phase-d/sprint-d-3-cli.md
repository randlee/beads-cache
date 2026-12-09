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
    - REQ-BDC-0801
    - REQ-BDC-0802
    - REQ-BDC-0805
    - REQ-BDC-0807
    - REQ-BDC-0810
    - NFR-BDC-0002
    - NFR-BDC-0005
adrs:
  - ADR-BDC-0009
  - ADR-BDC-0015
  - ADR-RUN-0201
  - ADR-RUN-0204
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

`bd-cache` and `bdc` stay the current binaries and the current `docs/bd-cache-cli/contract.md` (contract version 0.2.0). No renamed command, no new envelope, no removed public type. The seam is transport: every cache operation is an HTTP call to the daemon that d-2's store serves. The CLI does not open SQLite. Cron stays the scaffold's `sc_cron_schedules` on registry `sc-cron` 0.5.0. After the current CLI tests pass against that daemon, this sprint folds the finished public crates into `crates/` under their existing names, adds `crates/bd-cache-daemon`, deletes local `crates/sc-cron` and `app/`, and leaves one root workspace.

Create `app/crates/cli/src/bdc.rs` and `app/crates/daemon/src/bdc.rs`. d-1 does not leave stubs there. `app/crates/cli/**` is also on d-1's `owned_paths` where d-1 removed the widget commands; this sprint points the current command set at the daemon. `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, and `app/crates/daemon/src/routes.rs` are also on earlier sprints: d-1 removed widget routes, d-2 wired the sync job, and this sprint registers the contract route and folds the crate. `app/crates/api-types/**` is in `owned_paths` for a change this route requires; if those files do not change, leave them. `docs/architecture.md` is also on d-2's `owned_paths`: d-2 amended `ADR-BDC-0014`, and this sprint adds the `bd-cache-daemon` crate-layout row. `crates/bd-cache-sync/**` is also on d-2's `owned_paths`. The only edit here is deleting feature `sc-cron-0-2` when local `crates/sc-cron` is deleted. Do not edit the scaffold `sc_config::load` path, the schema crate, or `sync_job.rs`. Do not put back a hand-rolled reader for `.beads/bd-cache.toml`. The daemon's `FileSource` layers from d-2 stay the beads-file read. Bring every current test under `crates/bd-cache-cli/tests/` with the CLI. Edit a test only so the transport goes to the daemon. The assertions stay. Do not add `app/crates/cli/tests/contract/**` as a replacement suite. The same rule covers the current tests of `bd-cache`, `bd-cache-api`, `bd-cache-model`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`: they move with those crates at the fold, and their public APIs stay. The moved suites run after the fold.

Path-linked crates (`bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, `sc-bd-cli`) are not given new cache behavior. This sprint owns their paths so the fold keeps those package names and does not add another one. `crates/bd-cache-py` stays that path. Its disposition is deliverable 6. This is not a wheel: this sprint does not publish one, and the crate must not gain a dependency that opens the daemon's file.

## Deliverables

Copy sources are named on the items below. The fold destinations are the table in item 6. The phase plan points here and does not restate that table.

1. Copy-then-adapt the CLI transport from `crates/bd-cache-cli/src/commands/mod.rs`, `crates/bd-cache-sync/src/front_end.rs` (`execute`, `execute_api`, `FrontEnd::api_error`), and `crates/bd-cache-cli/src/commands/{cron,schedule,sync,tick}.rs`. Binaries `bd-cache` and `bdc` (`REQ-BDC-0805`). Argv becomes one JSON request, decoded by `bd-cache-api` (`REQ-BDC-0807`). The CLI sends that already-decoded `bd-cache-api` request to the daemon. It does not open the cache. One sc-command envelope on stdout for success, failure, and usage (`REQ-BDC-0801`). `--help` stays text on a TTY. Default format is `json`. Logs go to stderr. `docs/bd-cache-cli/contract.md` stays unchanged. Do not add a contract sprint.
2. Group (a) beads and group (b) cache, as contract §1 (`REQ-BDC-0801`, `ADR-BDC-0009`, `ADR-BDC-0015`). That includes `cache cron run`, `cache tick`, `cache schedule`, `cache sync`, and `cache scopes`. `cron run` and `tick` ask the daemon to run the d-2 Rust sync job. `cache schedule set|show|enable|disable|clear` and `sync use-python|use-builtin` are d-2 acceptance criterion 10: this sprint sends the decoded request, and the daemon reads and writes `sc_cron_schedules`. They do not open the file and do not construct `SqliteStore`. The current command names stay, including `sync use-python`. This sprint does not add Monty hook behavior or `PythonInvoker` work, and it does not publish a wheel.
3. Exits are the contract's 0, 2, and 3 (`REQ-BDC-0802`). When the daemon is down, the envelope carries `DAEMON.NOT_RUNNING`, kind `unavailable`, retryable yes, and exit 3 (typed non-usage error). That record lives in `docs/bd-cache-daemon/architecture.md` (deliverable 7). Do not add a row to `docs/bd-cache-cli/contract.md`. Do not use the scaffold example's exit 1, text default, or widget HTTP commands. Do not auto-start the daemon (`ADR-RUN-0204`, cited from sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag).
4. Flags, `BD_CACHE__*` env, and `.beads/bd-cache.toml` follow contract §2 (`REQ-BDC-0810`). The CLI sends the resolved repository settings to the daemon. The daemon still reads the toml and `metadata.json` with the d-2 `FileSource` layers. The CLI does not call `sc_config::load` for those files (`load` cannot take an explicit path, and the contract forbids that call). The CLI does not treat `config/default.json` as `bd-cache.toml`. A missing `bd-cache.toml` is valid. A `bd` key is still ignored.
5. The daemon route is registered from `app/crates/daemon/src/routes.rs` and implemented in `app/crates/daemon/src/bdc.rs`. Wire it from `app/crates/daemon/src/lib.rs`. The route body is the existing `execute_api` / `execute` call over the daemon's cache (`SharedDb` d-2 opened), not a second opener. `FrontEnd::api_error` maps a `CacheError` onto the envelope. Widget routes stay unregistered. `app/crates/api-types/**` changes only if this route needs a type that crate still holds; the request vocabulary stays the decoded `bd-cache-api` request.

   Signature. The CLI has already called `bd_cache_api::decode`. It POSTs that `Request` to one route, `POST /ops/bdc`. The daemon returns an sc-command envelope.

   ```rust
   // CLI sends the decoded request. It does not call compose or open SQLite.
   let decoded = bd_cache_api::decode(command, &request_json)?;
   // POST /ops/bdc
   // request:  the decoded bd_cache_api::Request as JSON
   // response: { "version": "1", "ok": true, "data": <Value> }
   //       or  { "version": "1", "ok": false,
   //             "error": { "kind", "code", "message", "details", "suggested_action" } }

   // Daemon body, over the daemon's cache. The CLI already decoded `command`.
   // Front-end variants (the split in commands/mod.rs) call execute.
   // Every other variant calls execute_api.
   let result = if decoded_is_front_end(&decoded) {
       bd_cache_sync::execute(&schedules, &decoded, &stop, FrontEnd::Cli).await
   } else {
       bd_cache_sync::execute_api(&table, &mut cache, &decoded, &facts).map(|data| data.to_json())
   };
   // CacheError becomes FrontEnd::Cli.api_error(e): kind, code, message, details, suggested_action.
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
   | service | `crates/bd-cache` | merge. Widget service calls are already gone. Cache operations stay the copied `bd-cache`. The daemon route calls `execute` / `execute_api`. No new package. |
   | schema | `crates/bd-cache-store` | merge. v3 DDL stays the copied `crates/bd-cache-store/src/schema.rs` text inside the store crate. The scaffold schema package does not remain. |
   | store-sqlite | `crates/bd-cache-store` | overwrite. The generated store role takes this name. `SharedDb` replaces `SqliteStore` as the opener. |
   | cli | `crates/bd-cache-cli` | merge. See the next paragraph. |
   | daemon | `crates/bd-cache-daemon` | move. |

   Generated `app/crates/cli` merges with copied `crates/bd-cache-cli` like this. Keep the generated binary shell that talks HTTP and does not link rusqlite. Replace its command dispatch with the copied `commands/` modules, adapted so `commands/mod.rs` sends the decoded request instead of calling `compose`. The copied tests move with the crate.

   The root workspace today pins rusqlite 0.41 (`Cargo.toml`). The scaffold store and registry `sc-cron` 0.5.0 use rusqlite 0.43. The fold unifies the root workspace on 0.43. One rusqlite remains after local `crates/sc-cron` is deleted.

   Names at the fold:

   | Name | What happens |
   |---|---|
   | `SqliteStore` | Leaves with its dependents. The daemon opens `SharedDb`. `compose` and `bd-cache-py` stop naming it. |
   | `FlockDrainLock` | Stays as the name of the flock `DrainLock`. It is not the SQL connection. |
   | `load_repo_config` | Leaves. The reader is the d-2 `FileSource` loader. Dependents stop calling it. |
   | `beads_dir` | Stays as the name of the path rule. |
   | `CacheScheduleStore` | Leaves with feature `sc-cron-0-2`. Live schedule access is `Cron<SharedDb>`. |

   `bd-cache-py` is not copied as-is. Disposition, following the moved `compose` and `SqliteStore` seam. This is not a wheel.

   | File | Disposition |
   |---|---|
   | `crates/bd-cache-py/src/compose.rs` | Stop calling `load_repo_config` and stop opening `SqliteStore`. Follow d-2's `FileSource` loader and the moved `compose` seam. The crate must not open the daemon's file. |
   | `crates/bd-cache-py/src/handle.rs` | `PyCache` / `Inner` today holds `SharedCache<SqliteStore, FlockDrainLock, BdCli>` and `ScheduleTable`. Follow that seam: no `SqliteStore`, no `CacheScheduleStore`. `FlockDrainLock` stays the flock name when the handle still takes a `DrainLock`. |
   | `crates/bd-cache-py/src/phase_b.rs` | `tick`, `schedule_*`, and `sync_use_*` today call `bd_cache_sync::execute` over the handle's `CacheScheduleStore`. Follow the moved `execute` seam from deliverable 5. Do not add a daemon client and do not publish a wheel. |

   Delete `app/` and local `crates/sc-cron`. Delete feature `sc-cron-0-2` in that same step. That deletion is the only edit under `crates/bd-cache-sync/**`. The root workspace then depends on crates.io `sc-cron` 0.5.0 and members one copy of each public crate.
7. Create `docs/bd-cache-daemon/requirements.md` and `docs/bd-cache-daemon/architecture.md`, and add the crate-layout row plus the per-crate index link in `docs/architecture.md`. No new `REQ-BDC` id. The row records that the daemon is the only opener (`ADR-RUN-0201`, cited from sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag) and that `bd-cache-store` is now the `SharedDb` store. In `docs/bd-cache-daemon/architecture.md`, record `DAEMON.NOT_RUNNING` as exit 3 (typed non-usage error), kind `unavailable`, retryable yes. The public contract stays unchanged: do not add that row to `docs/bd-cache-cli/contract.md`. d-1 acceptance criterion 5 and acceptance criterion 4 below are graded against this exit.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | ADR-RUN-0201 | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal`, before the fold | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 2 | REQ-BDC-0801 | `bdc issues get` and `bdc cache status` against a d-2 daemon and fake `bd` (`NFR-BDC-0005`) | one JSON envelope, exit 0, `data` shaped as the contract | a second stdout document, or the widget example body |
| 3 | REQ-BDC-0802 | Unknown flag, and a typed cache error | exits 2 and 3 as contract §4, each with one envelope | exit 1, or text on stdout without `--format text` |
| 4 | `docs/bd-cache-daemon/architecture.md` (ADR-RUN-0204, cited from sc-runtime tag `v0.5.0`) | CLI with no daemon | envelope code `DAEMON.NOT_RUNNING`, kind `unavailable`, retryable yes, exit 3. No database file created. `docs/bd-cache-cli/contract.md` is unchanged | exit 1, a new row in the public contract, the CLI creates or opens a SQLite file, or the CLI spawns the daemon |
| 5 | REQ-BDC-0801 | `bdc cache cron run --once` | the daemon runs one built-in sync (lease, drain, scopes, `bd-cache.run.v1`) and the CLI prints that reply | the CLI opens `sc_cron_schedule` or a second file |
| 6 | REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | the command still runs with defaults. Identity comes from the metadata `FileSource`. The toml's absence is the optional `FileSource` | the CLI requires the toml, treats `config/default.json` as `bd-cache.toml`, or calls `sc_config::load` for either beads file |
| 7 | NFR-BDC-0002 | a CLI `get` with the daemon already up | the latency is measured and the result recorded | a miss is "fixed" by linking the database into the CLI |
| 8 | ADR-RUN-0201 | After the fold, root workspace members | the public crates listed above are the members, `crates/bd-cache-daemon` exists, `app/` is gone, `crates/sc-cron` is gone, feature `sc-cron-0-2` is gone, rusqlite is 0.43, and `sc-cron` resolves to crates.io `0.5.0` | a second package named `sc-cron`, `app/` still present, the generated store still named `store-sqlite`, or rusqlite still 0.41 |
| 9 | the moved suites | After the fold, the moved test suites | `cargo test --workspace --exclude bd-cache-py --all-features` runs the moved suites of `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-daemon`, `sc-beads`, and `sc-bd-cli` | a moved suite is dropped, or a suite is replaced by a new table of checks |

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

`must_follow` d-2. The artifact is the daemon's `SharedDb` with v3 schema applied, the explicit schedule migration, `bd_cache_sync::run_builtin` callable without feature `testing` and with `sc-cron-0-2` off, no `bd-cache-store` and no root `sc-cron` in the daemon graph, and the beads `FileSource` layers. The CLI acceptance runs that daemon. Moving the schema and the sync job into a contract sprint would lengthen the path.

Merge d-2 into this branch before every dev and fix round once d-2 is pushed. d-2's PR merges first. Do not wait for d-2 QA.

## Out of this sprint

A daemon-speaking Python wheel (0.1 verbs, 0.2 methods, `CacheError`, `STORE_IN_USE`, `Cache.tick()`), release channels, an sc-publish pin bump, MCP, daemon auto-start, Monty conversion, and `PythonInvoker` work. `crates/bd-cache-py` keeps its name and path. Deliverable 6 is the seam edit, and it is not a wheel. The crate must not open the daemon's file. The only `crates/bd-cache-sync/**` edit is deleting feature `sc-cron-0-2`. Do not delete a current Python-hook test. Do not add a row to `docs/bd-cache-cli/contract.md`.
