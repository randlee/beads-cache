---
phase: d
status: planned
id: d-1
closure_type: integration
target_boundary: generated application workspace
track: scaffold
wave: 1
branch: sprint/d-1-scaffold
worktree: sprint/d-1-scaffold
recommended_agent: rust-developer
must_follow: []
parallel_safe: []
requirements:
  owns: []
  constrained_by:
    - ADR-RUN-0201
    - REQ-BDC-0107
    - REQ-BDC-0720
adrs:
  - ADR-RUN-0201
owned_paths:
  - "app/Cargo.toml"
  - "app/Cargo.lock"
  - "app/config/**"
  - "app/crates/service/**"
  - "app/crates/api-types/**"
  - "app/crates/daemon/**" # except src/sync_job.rs, src/bdc.rs, tests/cache_schema.rs, tests/bdc_routes.rs
  - "app/crates/cli/**" # except src/bdc.rs and tests/contract/**
  - "app/crates/schema/**" # widget example removal and the pairing-test quarantine only
  - "app/crates/store-sqlite/**" # widget table removal only; d-2 owns the product store
---

# Sprint d-1 — scaffold sqlite, cron, config, and the CLI

## Outcome

`app/` is the `just new --release` application from sc-runtime tag `v0.5.0` (`7fbfe33789d476da2d121e41aee1a25824085273`). `51e7fb42` is only the phase-h ancestor. The daemon opens one SQLite file, creates `sc_cron_schedules` on it, and loads scaffold config with `sc-config`. The CLI does not open that file. The BD-CACHE tables are not created. The widgets table, widget CLI, and `widgets.db` are removed. Phase C is not the source.

d-1 copies `designed/` to `app/` and then edits `app/crates/schema/**` and `app/crates/store-sqlite/**` only to remove the widget example and to quarantine `architecture_lists_adr_run_0305_once`. d-2 replaces the product schema and store. d-1 does not edit `src/sync_job.rs`, `tests/cache_schema.rs`, `src/bdc.rs`, or `tests/bdc_routes.rs`. Stubs at the two `bdc.rs` paths may exist so the crates build; they answer no contract command and d-3 replaces them. `REQ-BDC-0107` and `REQ-BDC-0720` are constraints on what this sprint must not implement.

## Deliverables

1. Import `designed/` from scratch commit `a488b21` (`scratch/phase-d-scaffold`) as `app/`. That tree is `just new <empty-dest> --var-file answers.json --release` from tag `v0.5.0` (`7fbfe337`) with `project_name` `bd-cache`, `db` `sqlite`, `cron` `true`, `mcp` `false`, `licence` `MIT`. Do not cherry-pick `a488b21`: it also adds `scaffold/` and `ASSESSMENT.md`. Do not import `scaffold/`. Record the tag in `app/` (a short `PIN` file is enough). Re-running `just new` inside this repo is not required. That command exits 1 in `just test` until the pairing test below is gone. `cargo check` of `designed/` already passed.
2. Delete or quarantine `app/crates/schema/tests/pairing.rs` `architecture_lists_adr_run_0305_once` so it does not read the host `docs/architecture.md`. The same relative path from `app/crates/schema` is this repo's architecture doc, which has no `## ADR-RUN-0305:` heading. The upstream generator bug is filed against sc-runtime separately and is not a bead under `bdc-vqt`. `cargo check` can pass while the test still fails. `cargo test` of `app/` is a gate only after the quarantine.
3. Depend on crates.io `0.5.0`. Do not add `[patch.crates-io]`. Do not add `app/` to the root workspace, and do not put root `sc-cron` 0.2.0 into the app workspace. The root still has path `sc-cron` 0.2.0 and rusqlite 0.41. The scaffold resolves registry `sc-cron` 0.5.0 and rusqlite 0.43.0.
4. Daemon open uses one `SharedDb`. Cron startup runs the statement that creates `sc_cron_schedules` on that handle (`designed/crates/daemon/src/cron.rs`). No second file. The generated `cron.rs` already registers `MontyInvoker`. Leave that registration in place. Do not add the sync job here.
5. Remove the sc-runtime example application: widget HTTP routes, widget CLI commands, the `widgets` table and widget types in `schema` and `store-sqlite`, `widgets.db` in `config/default.json`, and the tests that open it (`crates/cli/tests/widget.rs`, `crates/cli/tests/open/sqlite.rs`). `mcp=false` does not remove any of those. They are not beads-cache tables. d-2 must not have to delete them again while installing the v3 schema.
6. Scaffold process config is `sc_config::load` (`config/default.json`, optional `local.json`, env prefix). Do not read `.beads/bd-cache.toml` or `metadata.json` here. Do not point `sc_config::load` at those files. `load` cannot take an explicit path.
7. The CLI binary is the generated client. Its normal dependency tree has no `sc-runtime-db-sqlite`, rusqlite, or `bd-cache-store`; the scratch `cargo tree -p bd-cache-cli -e normal` confirmed that. After this sprint, no CLI test opens `widgets.db`. A missing daemon does not start the daemon (`ADR-RUN-0204` stays deferred). On the generated CLI, `--json` prints one envelope with code `DAEMON.NOT_RUNNING` and the process exits 1. Without `--json`, the process prints `error.to_string()` and still exits 1. The contract envelope and exits 0, 2, and 3 are d-3. On a host whose cargo `build.build-dir` is not writable, `cargo check` needs `CARGO_BUILD_BUILD_DIR` inside the worktree.

## Acceptance criteria

| # | Check | Pass | Fail |
|---|---|---|---|
| 1 | `cargo metadata --manifest-path app/Cargo.toml --locked` | `sc-storage`, `sc-runtime-db-sqlite`, `sc-cron`, `sc-config`, `sc-runtime`, `sc-invoke`, and `monty-invoke` resolve to crates.io `0.5.0` | a path dependency on the root `crates/sc-cron`, or a `[patch.crates-io]` |
| 2 | Daemon test opens one temp file | `sqlite_master` contains `sc_cron_schedules` and does not contain `widgets`, `meta`, `beads`, `edges`, `journal`, or `sync_state` | `widgets` exists, or any of those cache tables exist |
| 3 | Same test | the process creates no second `*.sqlite3` beside that file | a sibling database appears |
| 4 | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal` | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 5 | CLI with no daemon, invoked with `--json` | one JSON error, code `DAEMON.NOT_RUNNING`, exit 1, daemon not spawned, no database file created | the CLI opens a database, starts the daemon, or is graded as if it already used contract exits 0, 2, and 3 |
| 6 | Delete `config/default.json` and run the scaffold loader | `sc-config` reports the scaffold file missing | the loader treats `.beads/bd-cache.toml` as that file |
| 7 | Widget example | no widget CLI command, `config/default.json` does not name `widgets.db`, and no test opens `widgets.db` | a widget command, `widgets.db`, or `cli/tests/open/sqlite.rs` remains |
| 8 | `architecture_lists_adr_run_0305_once` | deleted or quarantined so it does not read the host `docs/architecture.md` | `cargo test` still runs that test against this repo's architecture doc |

`cargo test --manifest-path app/Cargo.toml --locked` passes after check 8. `cargo check` is not a substitute for that test gate. The root workspace tests are not this sprint's gate. The contract's one-envelope default and exits 0, 2, and 3 are d-3, not check 5.

## Dependencies

None inbound. d-2 and d-3 consume `app/`.

## Out of this sprint

BD-CACHE DDL, schedule migration, the sync job, contract command groups, Python, MCP, release channels, and any sc-publish pin bump. The pairing-test bug is filed against sc-runtime separately. This sprint only stops the copied test from reading the host architecture doc.
