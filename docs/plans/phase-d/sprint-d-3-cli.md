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
  - "app/crates/cli/src/lib.rs"
  - "app/crates/cli/src/main.rs"
  - "app/crates/cli/src/bdc.rs"
  - "app/crates/daemon/src/bdc.rs"
  - "app/crates/daemon/tests/bdc_routes.rs"
  - "crates/bd-cache/**"
  - "crates/bd-cache-api/**"
  - "crates/bd-cache-cli/**"
  - "crates/bd-cache-model/**"
  - "crates/bd-cache-store/**"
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

This instruction binds every sprint. Copy the current design where possible, then change only what must adapt. Reference the existing code by path. Do not redesign a crate whose seam did not move.

This sprint copies `crates/bd-cache-cli` (the `bdc` contract implementation and `tests/`) and changes only the transport: the CLI stops opening the database and talks to the daemon. Copy `crates/bd-cache`, `crates/bd-cache-model`, `crates/bd-cache-api`, `crates/bd-cache-py`, `crates/sc-beads`, and `crates/sc-bd-cli` as-is unless a seam forces an edit. Then fold every public crate into `crates/` under its existing name and delete `app/` and local `crates/sc-cron`.

Still three sprints, width 1. Critical path d-1 → d-2 → d-3. Do not add a sprint.

## Outcome

`bd-cache` and `bdc` stay the current binaries and the current `docs/bd-cache-cli/contract.md` (contract version 0.2.0). No renamed command, no new envelope, no removed public type. The seam is transport: every cache operation is an HTTP call to the daemon that d-2's store serves. The CLI does not open SQLite. Cron stays the scaffold's `sc_cron_schedules` on registry `sc-cron` 0.5.0. After the current CLI tests pass against that daemon, this sprint folds the finished public crates into `crates/` under their existing names, adds `crates/bd-cache-daemon`, deletes local `crates/sc-cron` and `app/`, and leaves one root workspace.

Create `app/crates/cli/src/bdc.rs` and `app/crates/daemon/src/bdc.rs`. d-1 does not leave stubs there. `app/crates/cli/src/lib.rs` and `app/crates/cli/src/main.rs` are also on d-1's `owned_paths`: d-1 removed the widget commands, and this sprint points the current command set at the daemon. `docs/architecture.md` is also on d-2's `owned_paths`: d-2 amended `ADR-BDC-0014`, and this sprint adds the `bd-cache-daemon` crate-layout row. Do not edit the scaffold `sc_config::load` path, the schema crate, `sync_job.rs`, or `crates/bd-cache-sync/**`. Do not put back a hand-rolled reader for `.beads/bd-cache.toml`. The daemon's `FileSource` layers from d-2 stay the beads-file read. Bring every current test under `crates/bd-cache-cli/tests/` with the CLI. Edit a test only so the transport goes to the daemon. The assertions stay. Do not add `app/crates/cli/tests/contract/**` as a replacement suite. The same rule covers the current tests of `bd-cache`, `bd-cache-api`, `bd-cache-model`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`: they move with those crates at the fold, and their public APIs stay.

Path-linked crates (`bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, `sc-bd-cli`) are not given new cache behavior. This sprint owns their paths so the fold keeps those package names and does not add another one. `crates/bd-cache-py` stays that path. This sprint does not publish a wheel, and the crate must not gain a dependency that opens the daemon's file.

## Deliverables

This sprint copies `crates/bd-cache-cli` (the `bdc` contract implementation and `tests/`). It then folds every public crate into `crates/` under its existing name (`bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `sc-beads`, `sc-bd-cli`, and `bd-cache-daemon`).

1. Copy `crates/bd-cache-cli` (the `bdc` contract implementation and `tests/`) and change only the transport. Binaries `bd-cache` and `bdc` (`REQ-BDC-0805`). Argv becomes one JSON request, decoded by `bd-cache-api` (`REQ-BDC-0807`), then sent to the daemon. One sc-command envelope on stdout for success, failure, and usage (`REQ-BDC-0801`). `--help` stays text on a TTY. Default format is `json`. Logs go to stderr.
2. Group (a) beads and group (b) cache, as contract §1 (`REQ-BDC-0801`, `ADR-BDC-0009`, `ADR-BDC-0015`). That includes `cache cron run`, `cache tick`, `cache schedule`, `cache sync`, and `cache scopes`. `cron run` and `tick` ask the daemon to run the d-2 Rust sync job. They do not open the file and do not construct `SqliteStore`. The current command names stay, including `sync use-python`. This sprint does not add Monty hook behavior or `PythonInvoker` work, and it does not implement the Python wheel.
3. Exits are the contract's 0, 2, and 3 (`REQ-BDC-0802`). When the daemon is down, the envelope carries `DAEMON.NOT_RUNNING` and a contract failure exit. Do not use the scaffold example's exit 1, text default, or widget HTTP commands. Do not auto-start the daemon (`ADR-RUN-0204`).
4. Flags, `BD_CACHE__*` env, and `.beads/bd-cache.toml` follow contract §2 (`REQ-BDC-0810`). The CLI sends the resolved repository settings to the daemon. The daemon still reads the toml and `metadata.json` with the d-2 `FileSource` layers. The CLI does not call `sc_config::load` for those files (`load` cannot take an explicit path, and the contract forbids that call). The CLI does not treat `config/default.json` as `bd-cache.toml`. A missing `bd-cache.toml` is valid. A `bd` key is still ignored.
5. Daemon routes in `app/crates/daemon/src/bdc.rs` execute the decoded command on the `SharedDb` d-2 opened (`ADR-RUN-0201`). No route opens a second connection. Widget routes stay unregistered.
6. After the contract checks pass, fold every public crate into `crates/` under its existing name, then replace the original bodies in place. The finished package names and paths are `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`, each under `crates/<name>`. The generated store role becomes `bd-cache-store`. The daemon becomes `crates/bd-cache-daemon`. Schema and service code lands inside those crates. Do not add a package name outside that list plus `bd-cache-daemon`. Delete `app/` and local `crates/sc-cron`. The root workspace then depends on crates.io `sc-cron` 0.5.0 and members one copy of each public crate. Do not edit `crates/bd-cache-sync/**`; d-2 already landed that crate.
7. Create `docs/bd-cache-daemon/requirements.md` and `docs/bd-cache-daemon/architecture.md`, and add the crate-layout row plus the per-crate index link in `docs/architecture.md`. No new `REQ-BDC` id. The row records that the daemon is the only opener (`ADR-RUN-0201`) and that `bd-cache-store` is now the `SharedDb` store.

## Acceptance criteria

| # | Root | Check | Pass | Fail |
|---|---|---|---|---|
| 1 | ADR-RUN-0201 | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal`, before the fold | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 2 | REQ-BDC-0801 | `bdc issues get` and `bdc cache status` against a d-2 daemon and fake `bd` (`NFR-BDC-0005`) | one JSON envelope, exit 0, `data` shaped as the contract | a second stdout document, or the widget example body |
| 3 | REQ-BDC-0802 | Unknown flag, and a typed cache error | exits 2 and 3 as contract §4, each with one envelope | exit 1, or text on stdout without `--format text` |
| 4 | ADR-RUN-0204 | CLI with no daemon | envelope code `DAEMON.NOT_RUNNING`, contract failure exit, no database file created | the CLI creates or opens a SQLite file, or spawns the daemon |
| 5 | REQ-BDC-0801 | `bdc cache cron run --once` | the daemon runs one built-in sync (lease, drain, scopes, `bd-cache.run.v1`) and the CLI prints that reply | the CLI opens `sc_cron_schedule` or a second file |
| 6 | REQ-BDC-0810 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | the command still runs with defaults. Identity comes from the metadata `FileSource`. The toml's absence is the optional `FileSource` | the CLI requires the toml, treats `config/default.json` as `bd-cache.toml`, or calls `sc_config::load` for either beads file |
| 7 | NFR-BDC-0002 | a CLI `get` with the daemon already up | the latency is measured and the result recorded | a miss is "fixed" by linking the database into the CLI |
| 8 | ADR-RUN-0201 | After the fold, root workspace members | the public crates listed above are the members, `crates/bd-cache-daemon` exists, `app/` is gone, `crates/sc-cron` is gone, and `sc-cron` resolves to crates.io `0.5.0` | a second package named `sc-cron`, `app/` still present, or the generated store still named `store-sqlite` |

The moved `crates/bd-cache-cli/tests/` suite is the proof. It calls the real daemon with fake `bd` (`NFR-BDC-0005`). It does not change `docs/bd-cache-cli/contract.md`. Run it before deleting `app/`. This table does not retire any current test.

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
```

`bd-cache-py` stays on `.github/workflows/python.yml`. This sprint does not publish the wheel.

## Dependencies

`must_follow` d-2. The artifact is the daemon's `SharedDb` with v3 schema applied, the explicit schedule migration, `bd_cache_sync::run_builtin` on default features with no `bd-cache-store` and no root `sc-cron` in the daemon graph, and the beads `FileSource` layers. The CLI acceptance runs that daemon. Moving the schema and the sync job into a contract sprint would lengthen the path.

Merge d-2 into this branch before every dev and fix round once d-2 is pushed. d-2's PR merges first. Do not wait for d-2 QA.

## Out of this sprint

A daemon-speaking Python wheel (0.1 verbs, 0.2 methods, `CacheError`, `STORE_IN_USE`, `Cache.tick()`), release channels, an sc-publish pin bump, MCP, daemon auto-start, Monty conversion, and `PythonInvoker` work. `crates/bd-cache-py` keeps its name, path, and current tests. The wheel must not open the daemon's file. Do not edit `crates/bd-cache-sync/**`. Do not delete a current Python-hook test.
