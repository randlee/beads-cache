# Phase D — scaffold beads-cache from sc-runtime v0.5.0

Status: planned. The phase decision is made: follow sc-runtime tag `v0.5.0`, not Phase C. `origin/integrate/phase-h` (`51e7fb42`) is the ancestor of that tag, not the bytes this phase generates from. This document is the sprint breakdown. It does not implement product code.

Plan branch: `plan/phase-d`, cut from `develop` at `4855f43`. Integration branch `integrate/phase-d` is cut later from `develop`. Sprint branches `sprint/d-<n>-<slug>` cut from that integration branch. This planning pass does not create or push them.

Parent epic: `bdc-vqt` (open). Child tasks: `bdc-vqt.1` (d-1), `bdc-vqt.2` (d-2, blocked by d-1), `bdc-vqt.3` (d-3, blocked by d-2). Do not close `bdc-vqt` in this pass.

## Binding owner instruction

Binding owner instruction: [intent.md](intent.md). Each rule lives once, in the sprint doc that owns it. Copy-source paths stay in that sprint's deliverables. Sprint count, width, the byte-for-byte schema, and `user_version` 3 stay in intent and in the wave table below.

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

## Binding decisions

Recorded for this plan (owner, 2026-12-08). No new child of `bdc-vqt` is added. Each decision lives in the sprint doc that owns it, listed under Decisions. The generate pin stays in the Pin table. This plan does not add a sprint.

## Decisions

Owner confirmation is [intent.md](intent.md) ("Binding owner instruction"). Do not reopen it.

- Scaffold import, widget removal, pairing-test quarantine, and the generated CLI's exit 3 for `DAEMON.NOT_RUNNING`: [sprint d-1](sprint-d-1-scaffold.md). d-1 amends REQ-BDC-1001 in place.
- Schedule migration, `Cron<SharedDb>`, `NewSchedule`, the `sc-cron-0-2` feature, and the beads `FileSource` loader: [sprint d-2](sprint-d-2-schema-sync.md).
- Contract CLI transport, the fold, and the `DAEMON.NOT_RUNNING` record: [sprint d-3](sprint-d-3-cli.md).

The owner decisions are ADR-BDC-0017 (Approved, 2026-12-08). That section is the one citation of the sc-runtime provenance. Sprint `adrs` lists name ADR-BDC-0017 and do not name `ADR-RUN-*`. d-1's acceptance criteria 2 to 5 root at ADR-BDC-0017. d-2 amends the `ADR-BDC-0014` / database-owner section so the live schedule table is `sc_cron_schedules` on `SharedDb`, and cites ADR-BDC-0017. d-3 records the crate-level decision in `docs/bd-cache-daemon/architecture.md`: `DAEMON.NOT_RUNNING` is a client transport error (kind `unavailable`, retryable yes, exit 3) outside contract §4, because the CLI has not reached the daemon on the Unix socket. The public contract gains no §4 row.

## Config

The beads-file reader is the d-2 `FileSource` loader in `app/crates/daemon/src/beads_files.rs`. See [sprint d-2](sprint-d-2-schema-sync.md). d-1 keeps scaffold `sc_config::load` and does not read the beads files. d-3 does not put `load_repo_config` back.

## Boundary map

No boundary manifest is declared for this repo (`.claude/project/quality-policy.md`). Crate edges today are the table in `docs/architecture.md`. The generate tree adds scaffold manifests under `designed/boundaries/`. d-1 copies those to `app/boundaries/`. They describe the generated application. They are not a new CI gate.

Sprints are cut from this map. The user locked three sprints and width 1, so the cut is one track of three waves, not a contract sprint plus parallel layer sprints.

| Boundary | Contract this phase changes | Edges that matter | Who writes it |
|---|---|---|---|
| Generated app workspace | Does not exist on `develop`. Import `designed/` as `app/`, a second Cargo workspace. | Registry `sc-cron` 0.5.0. Not a member of the root workspace. Does not member root `sc-cron` 0.2.0. | d-1 creates it |
| `BOUNDARY-bd-cache-schema`, `BOUNDARY-bd-cache-store-sqlite` | Widget `EngineStore` and the `widgets` table are removed. The product replacement is v3 DDL, the additive extensions, and `sc_cron_schedules`, applied with `SharedDb::apply_schema`. | Schema has no crate dependencies. Store depends on schema. The daemon applies SQL. Finished store package name is `bd-cache-store`. | d-1 removes the widget example and quarantines the pairing test. d-2 writes the product schema and store. |
| `BOUNDARY-bd-cache-daemon` | One `SharedDb`. `MontyInvoker` stays registered. The 0.5.0-facing sync modules are compiled inside the daemon package during d-2. Contract routes use the macOS Unix socket. Do not default to TCP. Finished path `crates/bd-cache-daemon`. | Scaffold depends on service and types. d-2 adds path deps on `bd-cache`, `bd-cache-model`, `sc-beads`, `sc-bd-cli`. No `bd-cache-store`. No root `sc-cron`. No path dependency on root `bd-cache-sync` during d-2. CLI is the only scaffold dependent. | d-1 the scaffold daemon, d-2 `sync_job.rs` and `src/sync/**`, d-3 `bdc.rs` and the fold |
| `bd-cache-sync` (existing crate) | d-2 builds the 0.5.0-facing modules inside `app/crates/daemon/src/sync/` and does not declare registry `sc-cron` 0.5.0 on root `crates/bd-cache-sync/Cargo.toml`. Modules that still need the 0.2.0 API sit behind feature `sc-cron-0-2`, which only the root workspace builds. After d-3, `bd_cache_sync::compose*` is removed. | The daemon does not path-depend on this crate during d-2. d-3 deletes `sc-cron-0-2`, moves the adaptations into this crate, adds the registry dependency, and may edit `tests/**` and the gated modules to finish the port onto `Cron<SharedDb>`. | d-2, then d-3 |
| `BOUNDARY-bd-cache-cli` | Widget commands removed. The current contract command set talks to the daemon over the Unix socket and does not open SQLite. Command names and the envelope stay. | Allowed scaffold dependency is the daemon, not the store. | d-1 removes widget commands. d-3 ports the current CLI onto that transport. |
| `BOUNDARY-bd-cache-service`, `BOUNDARY-bd-cache-types` | Widget types and widget service calls removed so `app/` builds. | Service depends on schema and store. Types depend on nothing. | d-1 |
| Beads files via sc-config | `FileSource` on `Layers`, feature `toml`. Not `sc_config::load`. Not `load_repo_config`. | Daemon only. | d-2 |
| Root workspace registry | One workspace. Local `crates/sc-cron` deleted. Dependency is crates.io `sc-cron` 0.5.0. `app/` deleted. `bd-cache-daemon` added. | Shared `Cargo.toml` / `Cargo.lock`. | d-3 |
| `bd-cache`, `bd-cache-model`, `bd-cache-api`, `sc-beads`, `sc-bd-cli` | Unchanged behavior. Path-linked from `app/` during d-1 and d-2. | Existing `docs/architecture.md` edges. | No edit in d-1 or d-2. d-3 owns the paths so the fold cannot invent another package name. |
| `bd-cache-py` | Stays `crates/bd-cache-py`. `handle.rs`, `compose.rs`, and `phase_b.rs` call the daemon over the UDS for `tick`, `schedule_*`, and `sync_use_*`, keeping those public names. This is not a wheel. `cargo build -p bd-cache-py` stays the gate. | The crate must not open the daemon's file. `SqliteStore`, `FlockDrainLock`, `CacheScheduleStore`, and `compose_tuned` are not what those files call after the fold. | d-3 |

## Wave table

One track, three waves. Authoritative `owned_paths` are the sprint docs. This table is the schedule. Schema and `user_version` are stated once in [intent.md](intent.md).

| Track | Wave | Sprint | closure_type | target_boundary | must_follow |
|---|---|---|---|---|---|
| phase-d | 1 | [d-1](sprint-d-1-scaffold.md) | integration | generated application workspace | — |
| phase-d | 2 | [d-2](sprint-d-2-schema-sync.md) | integration | SharedDb v3 schema and the sync job | d-1 |
| phase-d | 3 | [d-3](sprint-d-3-cli.md) | integration | contract CLI over the daemon, then the `crates/` fold | d-2 |

**Sprint count: 3. Critical path: 3** (`d-1 → d-2 → d-3`). **Width: 1.** Same-wave `owned_paths` do not intersect, because each wave has one sprint. There is no `parallel_safe` edge. Cross-wave overlap stays allowed. The shared-path table lists it.

`must_follow` trigger: the parent branch is pushed (not QA). Merge parent into child before every dev and fix round. The parent PR merges first.

d-2 consumes d-1's imported `app/` workspace: one `SharedDb`, `sc_cron_schedules` created, scaffold `sc_config::load`, the widget example gone, and `architecture_lists_adr_run_0305_once` quarantined. That tree is not a signature that can move to a contract sprint. Adding one would make a fourth sprint.

d-3 consumes d-2's daemon: v3 schema on `SharedDb`, the explicit `sc_cron_schedule` migration, the daemon-linked `run_builtin` inside `app/crates/daemon/src/sync/` callable with `sc-cron-0-2` off, no `bd-cache-store` and no root `sc-cron` in the daemon graph, no path dependency on root `bd-cache-sync`, and the beads `FileSource` layers. The CLI acceptance runs that daemon. A contract sprint in front of d-3 would lengthen the path.

## Owned paths

Sprint-doc `owned_paths` are the authoritative globs. Comments are not exclusions. d-1 does not create `app/crates/cli/src/bdc.rs` or `app/crates/daemon/src/bdc.rs`. d-3 creates those files. d-2 creates `app/crates/daemon/src/sync_job.rs`, `app/crates/daemon/src/beads_files.rs`, and `app/crates/daemon/src/sync/**`. d-2 does not add a replacement golden. The current store and sync tests move with the port.

`bd-cache`, `bd-cache-api`, `sc-beads`, and `sc-bd-cli` are path dependencies of `app/` during d-1 and d-2 and are not edited then. `crates/bd-cache-model/**` is on d-2's `owned_paths` only if `SchemaPackageRef` must accept sc-config's JSON value, and on d-3's for the fold. `bd-cache-store` is not a dependency of `app/`. Root `crates/sc-cron` is not a member of the app workspace, so the app resolves registry `sc-cron` 0.5.0 while the root workspace still members local `sc-cron` 0.2.0. Those are two Cargo package graphs. During d-2 the 0.5.0-facing sync modules are built only inside `app/`, and root `crates/bd-cache-sync/Cargo.toml` does not declare registry `sc-cron` 0.5.0. d-2 does not delete `bd-cache-store`, root `sc-cron`, `bd-cache-cli`, or `bd-cache-py`. d-3 replaces the `bd-cache-store` body with the generated store role, adds `crates/bd-cache-daemon`, deletes `app/` and local `crates/sc-cron`, deletes feature `sc-cron-0-2`, and may edit `crates/bd-cache-sync/tests/**` and the gated modules to finish the port onto `Cron<SharedDb>`.

Schema and service code from the scaffold lands inside the public crates named in [sprint d-3](sprint-d-3-cli.md). The fold does not add a package name outside that list.

### Paths two sprints both edit

These globs intersect across waves. They do not intersect inside a wave. Splitting them onto one owner would move the widget removal out of d-1, or the v3 schema, the sync registration, or the contract CLI out of the sprint the user assigned. A further sprint for the second edit would lengthen `d-1 → d-2 → d-3`. The `must_follow` artifact above is the consumed workspace or daemon, not "both sprints edit the file."

| Path | First edit | Second edit | Later edit |
|---|---|---|---|
| `app/crates/schema/**`, `app/crates/store-sqlite/**` | d-1 removes the widget example and quarantines `architecture_lists_adr_run_0305_once` | d-2 ports the current store body and its tests onto `SharedDb` | — |
| `app/crates/daemon/Cargo.toml`, `app/crates/daemon/src/lib.rs`, `app/crates/daemon/src/cron.rs` | d-1 removes widget routes and leaves `MontyInvoker` registered | d-2 registers the sync job on the in-app modules and adds path deps on `bd-cache`, `bd-cache-model`, `sc-beads`, and `sc-bd-cli`. It does not path-depend on root `bd-cache-sync`. | d-3 edits `Cargo.toml` and `src/lib.rs` to register the contract route and fold the crate |
| `app/crates/daemon/src/routes.rs` | d-1 removes widget routes | d-3 registers the `POST /ops/bdc` route | — |
| `app/crates/daemon/tests/**` | d-1 owns the named scaffold test files under this directory | d-2 adds migration, `FileSource`, and sync-registration tests | d-3 adds `tests/bdc_routes.rs` |
| `app/crates/cli/**` | d-1 removes widget CLI commands (`src/lib.rs`, `src/main.rs`, widget tests) | d-3 ports the current CLI so it talks to the daemon. Command names and the envelope stay. No new §4 error row | — |
| `app/crates/api-types/**` | d-1 removes widget types | d-3 only if the contract route still needs a type from that crate | — |
| `crates/bd-cache-sync/**` | d-2 gates the 0.2.0 API behind `sc-cron-0-2` and builds the 0.5.0-facing copies under `app/crates/daemon/src/sync/` | d-3 deletes `sc-cron-0-2`, moves those copies into this crate, and may edit `tests/**` and the gated modules to finish the port onto `Cron<SharedDb>` | — |
| `app/crates/daemon/src/sync/**` | d-2 builds the 0.5.0-facing sync modules here. The daemon does not path-depend on root `bd-cache-sync`. | d-3 moves them into `crates/bd-cache-sync` and deletes `app/` | — |
| `Cargo.toml`, `Cargo.lock`, `crates/bd-cache-cli/Cargo.toml`, `crates/bd-cache-py/Cargo.toml` | d-2, manifest-only: enable `sc-cron-0-2` on the root CLI and `bd-cache-py`. Do not add registry `sc-cron` 0.5.0 to `crates/bd-cache-sync/Cargo.toml`. | d-3 declares registry `sc-cron` 0.5.0 on that crate when local `sc-cron` is deleted, and updates the lockfile | — |
| `app/Cargo.toml`, `app/Cargo.lock` | d-1 creates the app workspace. d-2's further edit is manifest-only: path dependencies for the in-app sync modules (`bd-cache`, `bd-cache-model`, `sc-beads`, `sc-bd-cli`). No local `sc-cron`. | d-3 deletes `app/` | — |
| `crates/bd-cache-model/**` | d-2 only if `SchemaPackageRef` must accept sc-config's JSON value | d-3 owns the path so the fold keeps the package name | — |
| `docs/architecture.md` | d-2 amends `ADR-BDC-0014` and the database-owner rows so the live schedule table is `sc_cron_schedules` on `SharedDb`, citing ADR-BDC-0017, and applies the ADR-SYNC-0002 stay sentence and the ADR-SYNC-0006 feature sentence | d-3 adds the `bd-cache-daemon` crate-layout row and the per-crate index link, and applies the ADR-CLI-0001, ADR-STORE-0005, ADR-SYNC-0006, and ADR-PY-0003 sentences | — |
| `docs/sc-cron/requirements.md` | d-2 amends REQ-CRON-0013 and REQ-CRON-0014 in place | d-3 records that registry `sc-cron` 0.5.0 keeps REQ-CRON-0015, REQ-CRON-0017, and REQ-CRON-0018 as amended, and marks the local-crate ids the registry scheduler does not keep as superseded | — |
| `docs/bd-cache-store/architecture.md` | d-2 records the migration note | d-3 amends ADR-STORE-0005 | — |
| `docs/bd-cache-sync/architecture.md` | d-2 records that ADR-SYNC-0002's copied decision stays and names feature `sc-cron-0-2` on ADR-SYNC-0006 | d-3 deletes that feature in ADR-SYNC-0006 and names registry `sc-cron` 0.5.0 | — |
| `docs/requirements.md` | d-1 amends REQ-BDC-1001 in place | d-2 amends REQ-BDC-0001, REQ-BDC-0103, REQ-BDC-0720, REQ-BDC-0723, REQ-BDC-0724, REQ-BDC-0725, REQ-BDC-0729, and NFR-BDC-0007 in place | d-3 amends REQ-BDC-0910 in place |
| `docs/bd-cache-store/requirements.md` | d-2 amends REQ-STORE-0002, REQ-STORE-0003, REQ-STORE-0004, and REQ-STORE-0007 in place | d-3 restates the REQ-STORE-0007 reader change for the fold | — |

## Requirement ownership

No new requirement ids. `owns` stays empty. Each sprint doc's `requirements` frontmatter is the register. ADRs stay in that doc's `adrs`, not in `constrained_by`. In-place amendments are planned text in the sprint that lists the id. This plan does not edit the requirements files.

- [sprint d-1](sprint-d-1-scaffold.md)
- [sprint d-2](sprint-d-2-schema-sync.md)
- [sprint d-3](sprint-d-3-cli.md)

## Feature closure

Each phase behavior has one integration sprint. The sprint's Outcome is the closure statement.

- d-1: [sprint d-1](sprint-d-1-scaffold.md) Outcome.
- d-2: [sprint d-2](sprint-d-2-schema-sync.md) Outcome. `NFR-BDC-0007` is one writer connection plus the reader pool, amended by req-author.
- d-3: [sprint d-3](sprint-d-3-cli.md) Outcome.
- Later (wheel, release channels, MCP): [Explicitly later](#explicitly-later).

## Side-by-side, then `crates/`

`app/` is a separate workspace so the new daemon can be built while `crates/` still holds the original application as a reference. That split is how registry `sc-cron` 0.5.0 and local `sc-cron` 0.2.0 both exist during d-1 and d-2, in two package graphs. During d-2 the 0.5.0-facing sync modules are built only inside `app/`. Root `crates/bd-cache-sync/Cargo.toml` does not declare registry `sc-cron` 0.5.0 until d-3 deletes local `sc-cron`. Root `Cargo.lock` contains only local `sc-cron` 0.2.0. `app/Cargo.lock` contains only registry `sc-cron` 0.5.0.

d-3 is finished when the fold in [sprint d-3](sprint-d-3-cli.md) has run. The scaffold-crate mapping (destination and move, merge, or overwrite), the generated-CLI merge, the rusqlite 0.41-to-0.43 unification, and the name dispositions live in that sprint doc. This plan does not restate that table. `app/` and local `crates/sc-cron` are deleted in that same sprint. The v3 DDL and `user_version` stay as the wave table says.

## Explicitly later

These stay obligations. This phase must not claim they already passed on the new file.

- A daemon-speaking Python wheel: 0.1 verbs, 0.2 methods (`REQ-BDC-0812`), and `CacheError`. d-3 keeps `STORE_IN_USE` on a second `Cache()` in one process, and `tick`, `schedule_*`, and `sync_use_*` go over the UDS. The crate stays `crates/bd-cache-py`. This phase does not publish the replacement wheel, and that wheel must not open the daemon's file. If a later change must call something other than Rust, use Monty rather than Python.
- Release channels (`REQ-BDC-0813`).
- Daemon extras: MCP, and the Phase C readiness design. Widget routes are not deferred product behavior. d-1 removes them with the widget table and `widgets.db`. Who starts the daemon is d-3: `bdc` and Python `Cache` on first use.

## Phase C

Abandoned, and not a source of decisions: `db=none`, keeping `bd-cache-store` as the SQL owner, sc-runtime tag `v0.1.1` (`5af24c862fe7ed8dae8710b7bd64a84a29506b51`), and rusqlite 0.39. Proposed `ADR-BDC-0016` is superseded by ADR-BDC-0017. REQ-BDC-1002..1005 stay not binding. d-1 replaces the proposed body of REQ-BDC-1001 in place.
