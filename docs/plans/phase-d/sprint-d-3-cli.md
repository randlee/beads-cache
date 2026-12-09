---
phase: d
status: planned
id: d-3
closure_type: integration
target_boundary: bd-cache and bdc on the scaffold CLI, then public crates folded into crates/
track: cli
wave: 3
branch: sprint/d-3-cli
worktree: sprint/d-3-cli
recommended_agent: rust-developer
must_follow:
  - d-2
parallel_safe: []
requirements:
  owns: []
  constrained_by:
    - REQ-BDC-0801
    - REQ-BDC-0802
    - REQ-BDC-0803
    - REQ-BDC-0805
    - REQ-BDC-0810
    - NFR-BDC-0002
adrs:
  - ADR-BDC-0009
  - ADR-BDC-0015
  - ADR-RUN-0201
owned_paths:
  - "app/crates/cli/src/bdc.rs"
  - "app/crates/cli/tests/contract/**"
  - "app/crates/daemon/src/bdc.rs"
  - "app/crates/daemon/tests/bdc_routes.rs"
  - "crates/bd-cache-cli/**"
  - "crates/bd-cache-store/**"
  - "crates/bd-cache-py/**"
  - "crates/bd-cache-daemon/**"
  - "crates/sc-cron/**"
  - "app/**"
  - "Cargo.toml"
---

# Sprint d-3 — beads-cache CLI on the scaffold CLI

## Outcome

`bd-cache` and `bdc` are the scaffold CLI speaking `docs/bd-cache-cli/contract.md` (contract version 0.2.0). Every cache operation is an HTTP call to the daemon that d-2's store serves. The CLI does not open SQLite. The command set is the contract's two groups, not the scaffold's widget routes. After those checks pass, this sprint moves the finished public crates into `crates/` under their existing names, adds `crates/bd-cache-daemon`, deletes local `crates/sc-cron` and `app/`, and leaves one root workspace.

Replace the d-1 stubs at `app/crates/cli/src/bdc.rs` and `app/crates/daemon/src/bdc.rs`. Do not edit the scaffold `sc_config::load` path, the schema crate, or `sync_job.rs`. Do not put back a hand-rolled reader for `.beads/bd-cache.toml`. The daemon's `FileSource` layers from d-2 stay the beads-file read.

## Deliverables

1. Binaries `bd-cache` and `bdc` (`REQ-BDC-0805`). Argv becomes one JSON request, decoded by `bd-cache-api`, then sent to the daemon. One sc-command envelope on stdout for success, failure, and usage. `--help` stays text on a TTY. Default format is `json`. Logs go to stderr.
2. Group (a) beads and group (b) cache, as contract §1. That includes `cache cron run`, `cache tick`, `cache schedule`, `cache sync`, and `cache scopes`. `cron run` and `tick` ask the daemon to run the d-2 sync job. They do not open the file and do not construct `SqliteStore`. The hook and a new consumer row prefer Monty, as d-2 registered them. `sync use-python` stays the contract verb for a script Monty cannot run. This sprint does not implement the Python wheel.
3. Exits are the contract's 0, 2, and 3 (`REQ-BDC-0802`). When the daemon is down, the envelope carries `DAEMON.NOT_RUNNING` and a contract failure exit. Do not use the scaffold example's exit 1, text default, or widget HTTP commands.
4. Flags, `BD_CACHE__*` env, and `.beads/bd-cache.toml` follow contract §2 (`REQ-BDC-0810`). The CLI sends the resolved repository settings to the daemon. The daemon still reads the toml and `metadata.json` with the d-2 `FileSource` layers. The CLI does not call `sc_config::load` for those files (`load` cannot take an explicit path, and the contract forbids that call). The CLI does not treat `config/default.json` as `bd-cache.toml`. A missing `bd-cache.toml` is valid. A `bd` key is still ignored.
5. Daemon routes in `app/crates/daemon/src/bdc.rs` execute the decoded command on the `SharedDb` d-2 opened. No route opens a second connection. Widget routes stay unregistered.
6. Do not auto-start the daemon.

## Acceptance criteria

| # | Check | Pass | Fail |
|---|---|---|---|
| 1 | `cargo tree -p bd-cache-cli --manifest-path app/Cargo.toml -e normal` | no `sc-runtime-db-sqlite`, `rusqlite`, `sqlx`, or `bd-cache-store` | any of those appear |
| 2 | `bdc issues get` and `bdc cache status` against a d-2 daemon and fake `bd` | one JSON envelope, exit 0, `data` shaped as the contract | a second stdout document, or the widget example body |
| 3 | Unknown flag, and a typed cache error | exits 2 and 3 as contract §4, each with one envelope | exit 1, or text on stdout without `--format text` |
| 4 | CLI with no daemon | envelope code `DAEMON.NOT_RUNNING`, contract failure exit, no database file created | the CLI creates or opens a SQLite file, or spawns the daemon |
| 5 | `bdc cache cron run --once` | the daemon runs one built-in sync (lease, drain, scopes, `bd-cache.run.v1`) and the CLI prints that reply | the CLI opens `sc_cron_schedule` or a second file |
| 6 | Missing `.beads/bd-cache.toml`, with `metadata.json` present | the command still runs with defaults. Identity comes from the metadata `FileSource`. The toml's absence is the optional `FileSource` | the CLI requires the toml, treats `config/default.json` as `bd-cache.toml`, or calls `sc_config::load` for either beads file |
| 7 | `NFR-BDC-0002` | a CLI `get` with the daemon already up is measured and the result recorded | a miss is "fixed" by linking the database into the CLI |

Contract tests live in `app/crates/cli/tests/contract/**` and call the real daemon with fake `bd` (`NFR-BDC-0005`). They do not change `docs/bd-cache-cli/contract.md`.

## Dependencies

d-2. The daemon must already apply the schema, migrate, and register the sync invoker.

## Fold into `crates/`

After the contract checks pass, replace the original bodies in place. The finished package names and paths are `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`, each under `crates/<name>`. The generated store role becomes `bd-cache-store`. The daemon becomes `crates/bd-cache-daemon`. Delete `app/` and local `crates/sc-cron`. The root workspace then depends on crates.io `sc-cron` 0.5.0 and members one copy of each public crate.

## Out of this sprint

A daemon-speaking Python wheel (0.1 verbs, 0.2 methods, `CacheError`, `STORE_IN_USE`, `Cache.tick()`), release channels, an sc-publish pin bump, MCP, and daemon auto-start. `crates/bd-cache-py` keeps its name and path. The wheel must not open the daemon's file. A Monty hook does not finish that wheel.
