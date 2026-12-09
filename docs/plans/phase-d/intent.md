# Phase D intent

Phase D builds the beads-cache application from the sc-runtime `v0.5.0` scaffold, then puts the cache schema and the `bdc` contract on that scaffold. Phase C is not the source. Epic `bdc-aqd` is closed. This plan does not continue `docs/plans/phase-c`, `integrate/phase-c`, `db=none`, or `bd-cache-store` as the database.

The generate pin is sc-runtime tag `v0.5.0`, commit `7fbfe33789d476da2d121e41aee1a25824085273`. `51e7fb42a71c78c50bccd66e5184925403656402` (`origin/integrate/phase-h`) is only the phase-h ancestor, 39 commits before that tag. Read the tag. The sc-runtime working tree may be on another branch.

Phase D starts from `designed/` in scratch commit `a488b21` (`scratch/phase-d-scaffold`). That directory is `just new --release` at the tag. Do not cherry-pick `a488b21`: the commit also adds the earlier raw `scaffold/` tree and `designed/ASSESSMENT.md`. Do not move git branches.

## What this phase delivers

1. A generated application with one SQLite database, sc-cron in that database, sc-config, and the scaffold CLI. The widgets table, widget CLI, and `widgets.db` are the sc-runtime example, and d-1 removes them.
2. The BD-CACHE schema and the bd sync cron job on that same database. Hooks and cron jobs prefer Monty. Python remains only where Monty cannot do the job.
3. The beads-cache CLI contract on the scaffold CLI.
4. The finished public crates in `crates/`, under the names they have today. `app/` is the side-by-side working copy. d-1 through d-2 may build it next to the original so the original stays a reference. d-3 moves the finished code into `crates/` and removes `app/`. The public names that remain path members are `bd-cache`, `bd-cache-api`, `bd-cache-cli`, `bd-cache-model`, `bd-cache-store`, `bd-cache-sync`, `bd-cache-py`, `sc-beads`, and `sc-bd-cli`. The daemon, which has no crate today, lands at `crates/bd-cache-daemon`. Local `crates/sc-cron` is removed in that same move: the root workspace cannot member a crate named `sc-cron` and also depend on registry `sc-cron` 0.5.0.

`sc-beads` and `sc-bd-cli` stay the backend port, shared with btit. `bd-cache-model`, `bd-cache`, `bd-cache-api`, and `bd-cache-sync` stay the cache behavior the daemon calls. The application opens the file with `sc-runtime-db-sqlite`'s `SharedDb`. d-2 copies the v3 schema text into `app/` and edits `bd-cache-sync` so the daemon can path-depend it. d-3 then deletes `bd-cache-store` and the local `sc-cron`.

## Choices where the trees disagree

The local scheduler table and the phase-h scheduler table are different. The cache file today has `sc_cron_schedule` (version-2 columns) and `meta` key `sc_cron_schedule_version=2` (`ADR-BDC-0014`, `crates/bd-cache-store/src/schema.rs`). Phase-h sc-cron stores `sc_cron_schedules` (`id`, `name`, `body` JSON) on the application's `SharedDb`. Phase D uses the phase-h table as the only live schedule store. Existing v3 files are migrated in that same file. The phase does not keep both tables live and does not open a second database.

Today `bdc` and Python `Cache` open the cache file themselves. Phase-h `ADR-RUN-0201` (Active) says the daemon is the only process that opens the local database and clients reach it over HTTP. Phase D follows that. The scaffold CLI does not open SQLite. There is no temporary direct-open exception, because that would put `bd-cache-store` beside the daemon.

Configuration moves to sc-config. A second hand-rolled loader is not the long-term design, and this phase does not add a config crate. `sc_config::load` stays the scaffold process loader (`./config/default.json`, optional `local.json`, env prefix). It cannot read an optional explicit path: the signature takes an `AppName` and always reads `./config`, and `Loader` is `pub(crate)`. `.beads/bd-cache.toml` (a missing file is valid) and `.beads/metadata.json` (`dolt_database`, `project_id`) become `FileSource` layers on `Layers`. `.toml` needs sc-config's `toml` feature, which is off by default. The contract sentence that bdc does not call `sc_config::load` stays true, because that function is the wrong entry for these files.

## What this phase does not deliver

A daemon-speaking Python wheel, release channels, MCP, and daemon auto-start are later. `ADR-RUN-0204` is Deferred. `crates/bd-cache-py` keeps that name and that path; d-3 puts the crate back there and the wheel must not open the daemon's file. This phase does not publish the replacement wheel. The root workspace today is rusqlite 0.41 with a local `crates/sc-cron`; Phase C's sc-runtime `v0.1.1` and rusqlite 0.39 are abandoned and are not the pin. Proposed `ADR-BDC-0016` and `REQ-BDC-1001`..`1005` are not binding.

sc-publish is not a Phase D task. sc-runtime `v0.5.0` vendors sc-publish `595e65ce` (PR #261). sc-publish `origin/develop` is `d6e87c2` (PR #263), two commits later: an optional preflight channel input so strict sc-compose does not fail with `ERR_VAL_UNDECLARED_TOKEN`. That fix is already merged. `designed/` does not install sc-publish and has no release workflow. beads-cache's pin `66d11b2e34d638f9e9239c23621744cb971cee3d` (`release/sc-publish-pin.toml`) is an ancestor of `595e65ce`. A later consumer pin bump is optional if strict preflight rendering is required. This plan does not add a sprint for it and does not change the sc-publish repo.
