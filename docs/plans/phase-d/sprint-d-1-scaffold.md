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
recommended_model: sonnet
vertical_rationale: >
  The generated application boundary does not exist on develop. This sprint
  creates app/ from designed/ and removes the widget example that is threaded
  through the scaffold crates. Later sprints use that workspace. A contract
  sprint, or one sprint per scaffold crate, would add a sprint or lengthen
  d-1 → d-2 → d-3. Width stays 1.
must_follow: []
parallel_safe: []
requirements:
  owns: []
  constrained_by: []
adrs:
  - ADR-RUN-0201
  - ADR-RUN-0204
owned_paths:
  - "app/Cargo.toml"
  - "app/Cargo.lock"
  - "app/.cargo/**"
  - "app/.github/**"
  - "app/.gitignore"
  - "app/.sc-lint/**"
  - "app/AGENTS.md"
  - "app/CLAUDE.md"
  - "app/Justfile"
  - "app/README.md"
  - "app/PIN"
  - "app/boundaries/**"
  - "app/config/**"
  - "app/examples/**"
  - "app/sc-lint.toml"
  - "app/scripts/**"
  - "app/crates/api-types/**"
  - "app/crates/service/**"
  - "app/crates/cli/Cargo.toml"
  - "app/crates/cli/src/lib.rs"
  - "app/crates/cli/src/main.rs"
  - "app/crates/cli/tests/config_failure.rs"
  - "app/crates/cli/tests/open/**"
  - "app/crates/cli/tests/support/**"
  - "app/crates/cli/tests/transport_json.rs"
  - "app/crates/cli/tests/widget.rs"
  - "app/crates/daemon/Cargo.toml"
  - "app/crates/daemon/src/agent_error.rs"
  - "app/crates/daemon/src/composition.rs"
  - "app/crates/daemon/src/cron.rs"
  - "app/crates/daemon/src/lib.rs"
  - "app/crates/daemon/src/main.rs"
  - "app/crates/daemon/src/observability.rs"
  - "app/crates/daemon/src/observability_adapter_tests.rs"
  - "app/crates/daemon/src/open/**"
  - "app/crates/daemon/src/routes.rs"
  - "app/crates/daemon/tests/application_storage.rs"
  - "app/crates/daemon/tests/logging_config.rs"
  - "app/crates/daemon/tests/observability.rs"
  - "app/crates/daemon/tests/support/**"
  - "app/crates/schema/**"
  - "app/crates/store-sqlite/**"
paths_to_delete:
  - "app/crates/cli/tests/widget.rs"
  - "app/crates/cli/tests/open/sqlite.rs"
---

# Sprint d-1 — scaffold sqlite, cron, config, and the CLI

## Binding owner instruction

Binding owner instruction: [intent.md](intent.md). Copy sources for this sprint are in Deliverables. Sprint count, width, schema, and `user_version` stay as intent and the phase wave table state them.

## Outcome

`app/` is the `just new --release` application from sc-runtime tag `v0.5.0` (`7fbfe33789d476da2d121e41aee1a25824085273`). `51e7fb42` is only the phase-h ancestor. The daemon opens one SQLite file, creates `sc_cron_schedules` on it, and loads scaffold config with `sc-config`. The CLI does not open that file. The BD-CACHE tables are not created. The widgets table, widget CLI, and `widgets.db` are removed. Phase C is not the source.

This sprint implements no `REQ-BDC` id. It must not implement `REQ-BDC-0107` or `REQ-BDC-0720`. `ADR-RUN-0201` and `ADR-RUN-0204` are cited from sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`). This citation is that tag. `ADR-RUN-0201` (Active) is the daemon-only opener: clients use HTTP, a missing daemon is `DAEMON.NOT_RUNNING` and a non-zero exit, and report-only commands do not start the daemon. `ADR-RUN-0204` (Deferred) stays deferred: a missing daemon is not started. d-2 writes the adoption paragraph for both into the `ADR-BDC-0014` / database-owner section of this repo's `docs/architecture.md`. That paragraph is the later local anchor. Acceptance criteria 2 to 5 root at `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`), not at the paragraph d-2 has not written yet.

d-1 copies `designed/` to `app/` and then edits `app/crates/schema/**` and `app/crates/store-sqlite/**` only to remove the widget example and to quarantine `architecture_lists_adr_run_0305_once`. d-2 ports the current store body and its tests onto that scaffold open. The v3 DDL does not change. d-1 does not create `src/sync_job.rs`, `src/bdc.rs`, or `tests/bdc_routes.rs`. Those files belong to d-2 and d-3. Do not add a compile stub at either `bdc.rs` path. SQLite and cron in this sprint are the generated scaffold: `SharedDb`, registry `sc-cron` 0.5.0, and `sc_cron_schedules`. Do not keep the local `sc-cron` 0.2.0 table shape.

`app/crates/schema/**`, `app/crates/store-sqlite/**`, `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, `app/crates/daemon/src/cron.rs`, `app/crates/daemon/src/routes.rs`, `app/crates/cli/**` where this sprint edits it, `app/crates/api-types/**`, `app/boundaries/**`, and the named files under `app/crates/daemon/tests/` are also on a later sprint's `owned_paths`. The phase plan's shared-path table records why that overlap stays. Inside this wave, no other sprint matches these paths.

## Deliverables

This sprint copies the scaffold only: `designed/` from scratch commit `a488b21` (`scratch/phase-d-scaffold`) as `app/`. It does not copy `crates/bd-cache-store`, `crates/bd-cache-cli`, `crates/bd-cache-sync`, `crates/bd-cache`, `crates/bd-cache-model`, `crates/bd-cache-api`, `crates/bd-cache-py`, `crates/sc-beads`, or `crates/sc-bd-cli`.

1. Copy `designed/` from scratch commit `a488b21` (`scratch/phase-d-scaffold`) as `app/`. That tree is `just new <empty-dest> --var-file answers.json --release` from tag `v0.5.0` (`7fbfe337`) with `project_name` `bd-cache`, `db` `sqlite`, `cron` `true`, `mcp` `false`, `licence` `MIT`. Do not cherry-pick `a488b21`: it also adds `scaffold/` and `ASSESSMENT.md`. Do not import `scaffold/`. Record the tag in `app/PIN`. Re-running `just new` inside this repo is not required. That command exits 1 in `just test` until the pairing test below is gone. `cargo check` of `designed/` already passed. Root: generated application workspace. The pin is the phase plan's Pin table.
2. Delete or quarantine `app/crates/schema/tests/pairing.rs` `architecture_lists_adr_run_0305_once` so it does not read the host `docs/architecture.md`. The same relative path from `app/crates/schema` is this repo's architecture doc, which has no `## ADR-RUN-0305:` heading. The upstream generator bug is filed against sc-runtime separately and is not a bead under `bdc-vqt`. `cargo check` can pass while the test still fails. `cargo test` of `app/` is a gate only after the quarantine. Root: generated application workspace.
3. Depend on crates.io `0.5.0`. Do not add `[patch.crates-io]`. Do not add `app/` to the root workspace, and do not put root `sc-cron` 0.2.0 into the app workspace. The root still has path `sc-cron` 0.2.0 and rusqlite 0.41. The scaffold resolves registry `sc-cron` 0.5.0 and rusqlite 0.43.0. Root: generated application workspace.
4. Daemon open uses one `SharedDb`. Cron startup runs the statement that creates `sc_cron_schedules` on that handle (`designed/crates/daemon/src/cron.rs`). No second file. The generated `cron.rs` already registers `MontyInvoker`. Leave that registration. Do not build product behavior on it, and do not add the sync job here. Root: `ADR-RUN-0201` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`). d-2's adoption paragraph is the later local anchor, not this criterion's root.
5. Remove the sc-runtime example application: widget HTTP routes, widget CLI commands, the `widgets` table and widget types in `schema`, `store-sqlite`, `api-types`, and `service`, `widgets.db` in `config/default.json`, and the tests that open it (`crates/cli/tests/widget.rs`, `crates/cli/tests/open/sqlite.rs`). `mcp=false` does not remove any of those. They are not beads-cache tables. d-2 must not have to delete them again while installing the v3 schema. Root: generated application workspace.
6. Scaffold process config is `sc_config::load` (`config/default.json`, optional `local.json`, env prefix). Do not read `.beads/bd-cache.toml` or `metadata.json` here. Do not point `sc_config::load` at those files. `load` cannot take an explicit path. Root: generated application workspace. The beads `FileSource` loader is d-2.
7. The CLI binary is the generated client. Its normal dependency tree has no `sc-runtime-db-sqlite`, rusqlite, or `bd-cache-store`. After this sprint, no CLI test opens `widgets.db`. A missing daemon does not start the daemon. On the generated CLI, `--json` prints one envelope with code `DAEMON.NOT_RUNNING` and kind `unavailable`, and the process exits 3. Without `--json`, the process prints `error.to_string()` and exits 3. Exit 1 is not the pass. Kind `unavailable`, retryable yes, and exit 3 are the typed non-usage error d-3 records in `docs/bd-cache-daemon/architecture.md`. This sprint does not edit `docs/bd-cache-cli/contract.md`. The contract command set is d-3. On a host whose cargo `build.build-dir` is not writable, `cargo check` needs `CARGO_BUILD_BUILD_DIR` inside the worktree. Root: `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`). d-2's adoption paragraph is the later local anchor, not this criterion's root.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | generated application workspace | `cargo metadata --manifest-path app/Cargo.toml --locked` | `sc-storage`, `sc-runtime-db-sqlite`, `sc-cron`, `sc-config`, `sc-runtime`, `sc-invoke`, and `monty-invoke` resolve to crates.io `0.5.0` | a path dependency on the root `crates/sc-cron`, or a `[patch.crates-io]` |
| 2 | `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`) | Daemon test opens one temp file | `sqlite_master` contains `sc_cron_schedules` and does not contain `widgets`, `meta`, `beads`, `edges`, `journal`, or `sync_state` | `widgets` exists, or any of those cache tables exist, or the root is a paragraph d-2 has not written yet |
| 3 | `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`) | Same test | the process creates no second `*.sqlite3` beside that file | a sibling database appears |
| 4 | `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`) | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal` | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 5 | `ADR-RUN-0201` and `ADR-RUN-0204` in sc-runtime tag `v0.5.0`, `docs/architecture.md` in that tag (`## ADR-RUN-0201`, `## ADR-RUN-0204`) | CLI with no daemon, invoked with `--json` | one JSON error, code `DAEMON.NOT_RUNNING`, kind `unavailable`, exit 3, daemon not spawned, no database file created | exit 1, the CLI opens a database, or the CLI starts the daemon |
| 6 | generated application workspace | Delete `config/default.json` and run the scaffold loader | `sc-config` reports the scaffold file missing | the loader treats `.beads/bd-cache.toml` as that file |
| 7 | generated application workspace | Widget example | no widget CLI command, `config/default.json` does not name `widgets.db`, and no test opens `widgets.db` | a widget command, `widgets.db`, or `cli/tests/open/sqlite.rs` remains |
| 8 | generated application workspace | `architecture_lists_adr_run_0305_once` | deleted or quarantined so it does not read the host `docs/architecture.md` | `cargo test` still runs that test against this repo's architecture doc |

## Required validation

From the repository root, after check 8:

```bash
cargo test --manifest-path app/Cargo.toml --locked
```

`cargo check` is not a substitute. The root workspace is not d-1's closure gate. Check 5 grades the generated CLI at exit 3. The contract command set is d-3.

## Dependencies

None inbound. d-2 consumes this `app/` workspace. There is no parent to merge forward.

## Out of this sprint

BD-CACHE DDL, schedule migration, the sync job, contract command groups, Python, MCP, release channels, and any sc-publish pin bump. The pairing-test bug is filed against sc-runtime separately. This sprint only stops the copied test from reading the host architecture doc. Do not implement `REQ-BDC-0107` or `REQ-BDC-0720`.
