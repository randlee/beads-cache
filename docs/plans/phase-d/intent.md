# Phase D intent

## Binding owner instruction

This instruction binds every sprint. Copy the current design where possible, then change only what must adapt. Reference the existing code by path. Do not redesign a crate whose seam did not move.

Copy from these sources:

- `crates/bd-cache-store`: `src/schema.rs` (`V3_SCHEMA` and the extension tables), the store behavior, and `tests/` including `format_golden.rs` and `tests/fixtures/`
- `crates/bd-cache-cli`: the `bdc` contract implementation and `tests/`
- `crates/bd-cache-sync`: `run_builtin` (`src/run.rs`), `TickLease` (`src/lease.rs`), and `tests/`
- `crates/bd-cache`, `crates/bd-cache-model`, `crates/bd-cache-api`, `crates/bd-cache-py`, `crates/sc-beads`, `crates/sc-bd-cli`: public API and tests; copy as-is unless a seam forces an edit

Adaptations that are allowed, and only these:

- SQLite open moves to the scaffold `SharedDb` (`sc-runtime-db-sqlite`). Cron storage becomes the scaffold `sc_cron_schedules` and registry `sc-cron` 0.5.0. Same-file migration from `sc_cron_schedule`.
- The CLI stops opening the database and talks to the daemon.
- d-1 still imports `designed/` from scratch `a488b21` as `app/`, removes the widget example, and quarantines the pairing test.
- d-3 folds the result into `crates/` under the existing public crate names and deletes `app/` and local `crates/sc-cron`.

All existing tests are copied over. A test changes only to follow a seam that moved. Public interfaces stay the same. The cron expression grammar is the scaffold parser, and that is the one public narrowing. The BD-CACHE schema stays byte for byte. `user_version` stays 3. Cron and sync work in this phase is Rust. If a later change must call something other than Rust, use Monty rather than Python; that is later, not a deliverable.

Still three sprints, width 1. Critical path d-1 → d-2 → d-3. Do not add a sprint.

Phase D builds the beads-cache application from the sc-runtime `v0.5.0` scaffold, then puts the cache schema and the `bdc` contract on that scaffold. Phase C is not the source. Epic `bdc-aqd` is closed. This plan does not continue `docs/plans/phase-c`, `integrate/phase-c`, `db=none`, or `bd-cache-store` as the database.

The generate pin is sc-runtime tag `v0.5.0`, commit `7fbfe33789d476da2d121e41aee1a25824085273`. `51e7fb42a71c78c50bccd66e5184925403656402` (`origin/integrate/phase-h`) is only the phase-h ancestor, 39 commits before that tag. Read the tag. The sc-runtime working tree may be on another branch.

Phase D starts from `designed/` in scratch commit `a488b21` (`scratch/phase-d-scaffold`). That directory is `just new --release` at the tag. Do not cherry-pick `a488b21`: the commit also adds the earlier raw `scaffold/` tree and `designed/ASSESSMENT.md`. Do not move git branches.

## What this phase delivers

1. A generated application with one SQLite database, sc-cron in that database, sc-config, and the scaffold CLI. The widgets table, widget CLI, and `widgets.db` are the sc-runtime example, and d-1 removes them.
2. The BD-CACHE schema and the Rust bd sync cron job on that same database.
3. The beads-cache CLI contract on the scaffold CLI.
4. The finished public crates in `crates/`, under the names they have today. `app/` is the side-by-side working copy. d-1 through d-2 may build it next to the original so the original stays a reference. d-3 moves the finished code into `crates/` and removes `app/`. The public names that remain path members are `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`. The daemon, which has no crate today, lands at `crates/bd-cache-daemon`. Local `crates/sc-cron` is removed in that same move: the root workspace cannot member a crate named `sc-cron` and also depend on registry `sc-cron` 0.5.0.

`sc-beads` and `sc-bd-cli` stay the backend port, shared with btit. `bd-cache-model`, `bd-cache`, `bd-cache-api`, and `bd-cache-sync` stay the cache behavior the daemon calls. The application opens the file with `sc-runtime-db-sqlite`'s `SharedDb`. d-2 ports the current `bd-cache-store` body and its tests onto that open, and edits `bd-cache-sync` so the daemon can path-depend it. d-3 ports the current CLI onto the daemon, then folds the public crates back into `crates/` under the same names, deletes `app/` and the local `sc-cron`, and points the root workspace at crates.io `sc-cron` 0.5.0.

## What moves unchanged

Owner confirmation, binding. Do not reopen it.

SQLite and cron are the sc-runtime scaffold's, as generated: `SharedDb`, registry `sc-cron` 0.5.0, and the scaffold schedule table `sc_cron_schedules`. The cron schema may change from today's `sc_cron_schedule`. Do not keep the local `sc-cron` 0.2.0 table shape or a second scheduler.

The BD-CACHE schema does not change. V3 DDL and the extension tables stay byte for byte. `user_version` stays 3. All current tests are brought over. All public interfaces stay the same. The cron expression grammar is the scaffold parser, and that is the one public narrowing. Still three sprints, width 1. `app/` is the side-by-side working copy during the port. d-3 folds the public crates into `crates/` under the same names and deletes `app/` and local `sc-cron`.

1. Every existing test in the public crates moves with the port. Do not drop a test because a sprint wrote an acceptance table. Edit a test only to follow a seam that actually moved: who opens the file, CLI transport to the daemon, or the cron-parser seam. On that seam the five-field success assertions change to a six- or seven-field equivalent, and every other assertion stays.
2. Public interfaces stay: crate names, the `bd-cache` and `bdc` binaries, the bdc contract, and the library APIs of `bd-cache`, `bd-cache-api`, `bd-cache-model`, `bd-cache-sync`, `bd-cache-store`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`. No renamed command, no new envelope, no removed public type. The cron expression grammar is the scaffold parser (registry `sc-cron` 0.5.0 `CronExpr::parse`), and that is the one public narrowing. Five-field input is rejected. Six-field, seven-field, and `@macro` expressions follow that parse. Do not normalize a five-field input by prepending a field.
3. The BD-CACHE schema stays. Do not invent tables. Schedule rows move from `sc_cron_schedule` onto the scaffold table `sc_cron_schedules` in the same file, so registry sc-cron 0.5.0 can read them. That is the cron schema the scaffold generated. It is not a new cache schema.

Phase D cron and sync work is Rust. Calling anything other than Rust is out of scope. Monty conversion, `PythonInvoker` work, and a Monty-over-Python hook redesign are not sprint deliverables. If a later change must call something other than Rust, use Monty rather than Python. Do not implement that here. Do not delete a current Python-hook test, and do not add new Monty hook work. The scaffold may already register `MontyInvoker`; leave that registration, and do not build product behavior on it in these three sprints.

## Choices where the trees disagree

Settled by the confirmation above. The cache file today has `sc_cron_schedule` (version-2 columns) and `meta` key `sc_cron_schedule_version=2` (`ADR-BDC-0014`, `crates/bd-cache-store/src/schema.rs`). The scaffold stores `sc_cron_schedules` (`id`, `name`, `body` JSON) on `SharedDb`. That is the only live schedule store. Existing rows are migrated in that same file. The phase does not keep the 0.2.0 table shape live and does not open a second database.

Today `bdc` and Python `Cache` open the cache file themselves. Phase-h `ADR-RUN-0201` (Active) says the daemon is the only process that opens the local database and clients reach it over HTTP. Phase D follows that. The scaffold CLI does not open SQLite. There is no temporary direct-open exception, because that would put `bd-cache-store` beside the daemon.

Configuration moves to sc-config. A second hand-rolled loader is not the long-term design, and this phase does not add a config crate. `sc_config::load` stays the scaffold process loader (`./config/default.json`, optional `local.json`, env prefix). It cannot read an optional explicit path: the signature takes an `AppName` and always reads `./config`, and `Loader` is `pub(crate)`. `.beads/bd-cache.toml` (a missing file is valid) and `.beads/metadata.json` (`dolt_database`, `project_id`) become `FileSource` layers on `Layers`. `.toml` needs sc-config's `toml` feature, which is off by default. The contract sentence that bdc does not call `sc_config::load` stays true, because that function is the wrong entry for these files.

## What this phase does not deliver

A daemon-speaking Python wheel, release channels, MCP, and daemon auto-start are later. `ADR-RUN-0204` is Deferred. `crates/bd-cache-py` keeps that name and that path; d-3 puts the crate back there and the wheel must not open the daemon's file. This phase does not publish the replacement wheel. The root workspace today is rusqlite 0.41 with a local `crates/sc-cron`; Phase C's sc-runtime `v0.1.1` and rusqlite 0.39 are abandoned and are not the pin. Proposed `ADR-BDC-0016` and `REQ-BDC-1001`..`1005` are not binding.

sc-publish is not a Phase D task. sc-runtime `v0.5.0` vendors sc-publish `595e65ce` (PR #261). sc-publish `origin/develop` is `d6e87c2` (PR #263), two commits later: an optional preflight channel input so strict sc-compose does not fail with `ERR_VAL_UNDECLARED_TOKEN`. That fix is already merged. `designed/` does not install sc-publish and has no release workflow. beads-cache's pin `66d11b2e34d638f9e9239c23621744cb971cee3d` (`release/sc-publish-pin.toml`) is an ancestor of `595e65ce`. A later consumer pin bump is optional if strict preflight rendering is required. This plan does not add a sprint for it and does not change the sc-publish repo.
