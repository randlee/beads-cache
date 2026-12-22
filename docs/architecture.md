# beads-cache Architecture

Status: approved. ADR-BDC-0001..0007 are Approved by lead ruling (2026-10-24); ADR-BDC-0008 is Draft for a later phase; ADR-BDC-0009 is Approved (lead ruling S60, 2026-10-25). ADR-BDC-0010 is Approved (lead ruling S82, 2026-10-25) and amended by ADR-BDC-0012. ADR-BDC-0011..0015 are Approved (Rand, 2026-10-26). ADR-BDC-0017 is Approved (owner, 2026-12-08), supersedes Proposed ADR-BDC-0016, and amends the Approved ADRs named in that section. Plan: `docs/plans/phase-b/phase-b-boundary.md`.

## Overview

beads-cache extracts the beads SQLite cache from its first consumer, where it
runs today alongside an integrated TUI and other orchestration features. The design is baselined on that in-use
implementation, limited to the cache functionality and delivered first as an
MVP; where beads-cache departs from the baseline design, an ADR here
records why.

beads-cache is built against sc-runtime, which is being specified in
parallel. sc-runtime is an upstream dependency: its interfaces and
consumer contract constrain this architecture, and gaps go back to the
sc-runtime team as requests rather than local workarounds.

- Baseline (the contract): the first consumer's cache design document (the
  baseline design) and its reference Python implementation (the baseline
  Python implementation: the cache, its models and its cron script). Acceptance
  suite: the baseline acceptance suite (44 tests) and the baseline cron suite
  (13), with bd-1.3.1 fixtures. Their locations and the design tracker are
  recorded in git history. Where the baseline design and the Python code
  disagree, report it to the first consumer.
- Upstream dependency: sc-runtime (https://github.com/randlee/sc-runtime).

CLI: the primary command is `bd-cache`, with the alias `bdc`.

Backend research: [bd serve HTTP API](research/bd-serve-http.md) and
[DoltHub sync without a local server](research/dolthub-sync.md).

## Target Design

Status: draft direction, agreed in discussion 2026-10-23; the ADRs below carry
the decisions.

beads-cache is a **filtered local replica** of a beads database. bd databases
grow large (sc-obs is already over 1 GB), so the cache never copies a whole
database: it holds only the beads in its configured sync scopes, kept in step
with a local or remote dolt server through `bd`. That filtered store is the
point of the product: fast local reads for local work, and a local data store
for an HTTPS MCP server.

The backend is allowed to be slow or unreachable. A dolt server on another
machine behind flaky wifi, or a host at 100% CPU where every `bd` call takes
seconds, must not slow or fail local work. Reads come from the cache with
their staleness reported, writes are journaled, and the drain and sync catch
up when the backend responds (ADR-BDC-0005).

### Layers

```
 front ends:   bdc / bd-cache CLI      HTTPS MCP server      (later) read-only /v0 facade
                 (BD-CACHE contract)    (streamable HTTP + auth)
                        \                   |                    /
 core library:            bd-cache: SQLite store, sync scopes, journal, drain
                                          |
 backend port:            sc-beads traits: sc-bd-cli (phase a)
                                     sc-bd-http (later)
                                          |
 backend:                 bd  ->  dolt sql-server (local, shared or Hosted Dolt)
                                  or embedded dolt + dolthub:// remote via bd sync
 runtime:                 sc-runtime (process model, sync task scheduling)
```

- The core library knows nothing about its front ends. `bdc` keeps the
  baseline design's CLI contract so the first consumer's hooks and cron keep
  working.
- The MCP server is a second front end over the same core. No upstream beads
  project offers MCP over HTTP today (`beads-mcp` is stdio only, and
  `bd serve` is HTTP but not MCP), so beads-cache provides it.
- Python bindings (maturin / PyO3) are a third front end, built in phase a
  (sprint a-8): a `bd-cache-py` crate wrapping the concrete composition
  (`SqliteStore`, its drain lock, `BdCli`) with the verbs the first consumer
  uses, so it replaces the baseline Python implementation in process. They
  need nothing from sc-runtime; the first consumer keeps its own scheduling
  through its own cron scheduler.
- All writes go through `bd` (see the research docs: writes through the
  DoltHub SQL API bypass bd's guards and events journal).

### Repository configuration

bdc is set up from `.beads/bd-cache.toml`, next to bd's own files, since the
cache is an extension of bd. It sets `cache_path` (default `.bd-cache/<dolt_database>.bd-cache.sqlite3`,
with the drain lock beside it), so btit and other consumers find the cache
wherever it lands. Pointing `cache_path` at a different file switches caches
in one line; that makes separate caches with unrelated schema packages
possible (different teams, different skills), though it is not a feature to
encourage. It also names the sync scopes, the timeouts
in `CacheConfig`, and the schema packages to load by path, for example
a skill's `schemas/` directory, each with an optional enforcement
override (ADR-BDC-0008). Loading it goes through sc-config after sc-runtime
integration; phase a's core takes the resulting `CacheConfig` as plain
values. Phase a loads it with `bd-cache-store`'s `load_repo_config`
(`RepoConfig`; since sprint b-8 a `[tick]` table is `CONFIG_INVALID`, the file
naming no code to run, REQ-BDC-0724). Its relation
to the first consumer's phase configuration files is settled in ADR-SYNC-0007
(`bd-cache-sync/architecture.md`): the phase files stay the consumer's, and the
sync task reads their root and recipient. *Superseded by ADR-SYNC-0008 (ADR-SYNC-0007 is
Superseded):* the sync reads no consumer file; its scopes come from `.beads/bd-cache.toml` and
the store's registry (ADR-BDC-0013). Moving the loader to sc-config is the later step.

### Data flow

- **Read:** a front end reads the cached row with that bead's pending journal
  entries replayed on top. A `get` outside every scope may make one `bd`
  fetch. A `list` or `ready` outside every scope is refused with an error
  that names the configured scopes; it is never answered from a partial
  cache.
- **Write:** validated, checked against its precondition, and journaled. The
  reply says the write is journaled (with its `seq`), not that it has
  landed. The MCP write tools say this explicitly and may offer an optional
  wait for the drain.
- **Drain:** applies journaled writes through the backend port in `seq`
  order, with achieved checks, preconditions and read-back (baseline design).
- **Sync:** the sync task (`bd-cache-sync` on `sc-cron` in phase a, on sc-runtime later) refreshes each active scope from
  its own cursor, then refreshes the scope's ready/blocked base from
  `bd blocked -l` and `bd ready -l`; reads adjust that base for our journaled
  writes without a bd call (ADR-BDC-0002).

### Open questions

- ~~Which scope kinds besides `phase-<x>` come first (label set, assignee,
  status).~~ *Answered by ADR-BDC-0013:* a scope is a named bd filter.
- Whether rows are stored in full or as `--brief` rows with full text fetched
  on demand. Needs measurement; full rows are the BD-CACHE baseline.
- MCP auth model (bearer token file like `bd serve`, or OAuth) and which MCP
  tools ship first. Create and comments are out of BD-CACHE v1 but a
  general-purpose MCP will need them.
- Automatic prune of closed scopes (an open item in the baseline design).

## Crate Layout

Status: as shipped by sprints a-1 to a-8 for phase a. Phase a builds only the
crates that do not depend on sc-runtime crates (sc-config, sc-transport,
sc-command, sc-runtime), which are being built in parallel. sc-runtime has no
cron or scheduler crate today, so phase a also prototypes one here (`sc-cron`)
and builds the sync task on it, to finish more of the deliverables before
integrating with sc-runtime.

| Crate | Responsibility | May depend on | Phase |
|---|---|---|---|
| `bd-cache-model` | Pure cache types on top of `sc-beads` rows: `Op` (parse, args JSON, overlay, achieved), journal entries, `replay`, the `CacheStore` and `DrainLock` ports with `FakeStore`, `CacheConfig`, `DrainBudget`, reply and report types, `CacheError` with every `BD_CACHE.*` code and the backend-error mapping (ADR-BDC-0003). Phase B (sprint b-7): scopes as named bd filters, `ScopeName`, `ScopeId(ScopeName)`, `ScopeFilter` (`All` / `Criteria`, validated once, with the one conversion to `sc_beads::ScopeFilter`) and `Scope { id, filter }` (ADR-BDC-0013); the 0.1 rule in the compatibility module (`LEGACY_SCOPE_PREFIX`, ADR-BDC-0012); `IngestSnapshot`, `FailingSince`, `LeaseHolder`, `HookState` and `TickBudget`; the codes `CONFIG_INVALID`, `INGEST_INVALID`, `SCHEDULE_INVALID`, `TICK_RUN_FAILED`, `TICK_IN_FLIGHT` and `CacheError::outage` (REQ-BDC-0729). Sprint b-8: the sender port (`sender.rs`) and the `[tick]` table are removed; `.beads/bd-cache.toml` cannot name code to run (`[tick]`, `[tick.hooks]`, `[tick.sync]` are refused, ADR-SYNC-0008) | `sc-beads`, serde, serde_json, toml (private: parses `RepoConfig`, no toml type in the API; ADR-MODEL-0004) | a; b (b-7, b-8) |
| `sc-beads` (shared, published) | Beads backend contract only: btit's `BeadsBackend`, `CliBackend` and `DoltOperations` traits plus the cache extensions (batched `--id` and `--updated-after` lists, guarded update and close with reason, per-call deadline, `/v0`-aligned patch, backend fingerprint), strict and tolerant rows, btit's `BeadsError` unchanged plus `BeadsCacheError` and `Refusal` for the cache calls, `Clock` and `Deadline`, a `FakeBackend` test double (ADR-BDC-0007). Sprint b-7: `ScopeFilter` gains `All` and `Criteria { labels_all, labels_any, issue_type, assignee }` (no status), with `validate` refusing an empty `Criteria` before any bd call (`BeadsCacheError::Invalid`); `FakeBackend` answers every variant, and the contract suite checks each against the bd 1.3.1 scope-filter recording (ADR-BDC-0013) | serde, serde_json, sha2, tracing | a |
| `sc-bd-cli` (shared, published) | The bd CLI implementation of the `sc-beads` traits, ported from btit-cli and btit-bd: invoker with a recording test double, probes and version gates, dolt-mode detection, per-project locks; exit 13 as a typed refusal. Sprint b-7: the `bd list`, `bd blocked` and `bd ready` argv of each `ScopeFilter` variant (ADR-BDC-0013's table, never a status), `FakeBd` and the `fake-bd` binary answering each, with bd 1.3.1 fixtures | `sc-beads`, serde_json, tracing | a |
| `sc-bd-http` (shared, published) | The `bd serve` HTTP implementation of the same traits | `sc-beads` | when bd releases the `id` and `updated_after` filters |
| `bd-cache-store` | Implements `CacheStore` and `DrainLock` over SQLite: BD-CACHE v3 tables unchanged plus additive tables and nullable columns, file location from `.beads/metadata.json`, meta and rebuild rule, journal, scopes and membership, edges index, outage record, cross-process drain lock (`flock`). Sprint b-7: the ADR-STORE-0006 extensions (pinned by the format golden), the scope registry with filters, `ingest_scope`, failure state and marking, lease and hook state, and `CacheScheduleStore`, sc-cron's `ScheduleStore` over the cache's one connection (ADR-BDC-0014) | `bd-cache-model`, `sc-beads` (logging through `sc_beads::logging::tracing`), `sc-cron` (ADR-BDC-0014), rusqlite (bundled), fs4, serde_json (the list and the test-only features are ADR-STORE-0005, amended by ADR-BDC-0014) | a; b (b-7) |
| `bd-cache` (core library) | `Cache`: get, list, write, drain, sync, resolve, prune, status, the ready base and local adjustment (ADR-BDC-0002) and outage handling (ADR-BDC-0005); shared `view`, `backend_check` and `miss` helpers; takes a `CacheConfig` and a `Clock` | `bd-cache-model`, `sc-beads` | a |
| `bd-cache-api` (ADR-BDC-0009; `docs/bd-cache-api/`) | Request and data models, the shared request decoder, the operation layer (filters, paging, order, `/v0` mapping), the error table (`ERROR_TABLE`, `ApiError`), schemars request schemas, the shared fixtures; no sc-command, no clap (CI-checked) | `bd-cache`, `bd-cache-model`, `sc-beads`, serde, serde_json, schemars | b |
| `bd-cache-cli` (binaries `bd-cache`, `bdc`; ADR-BDC-0009; `docs/bd-cache-cli/`) | JSON-first CLI per `docs/bd-cache-cli/contract.md` (sprint b-3): clap argv to the JSON request, `bd_cache_api::decode` then `execute`, one sc-command envelope on stdout, `--format text`, `--help` (text on a terminal), the stderr log. Config: `.beads/bd-cache.toml` read by the store's rules (a `bd` key ignored) plus `BD_CACHE__*` env overrides and flags, opened through `bd_cache_sync::compose_with_config`; no sc-config dependency until it offers a missing-allowed file source. The `fake-bd` harness behind feature `fake-bd` (ADR-CLI-0001, 0002). Sprint b-8 (ADR-BDC-0015, ADR-SYNC-0008): the `cache` commands `scopes add|set|remove|list|ingest|announce`, `schedule set|show|enable|disable|clear`, `cron run [--once]`, `tick` and `sync use-python|use-builtin`; `cron run` runs bd-cache-sync's `SystemSchedules::cron_run` (sc-cron's worker over `CacheScheduleStore` with the sync resolver) and stops on `SIGINT`/`SIGTERM`/`SIGHUP` (Ctrl-C/Ctrl-Break on Windows), its runs in flight given the grace period before their bd calls and trees are killed; the other phase-B verbs run through `bd_cache_sync::execute`; the legacy-directory refusal is removed; a `fake-python` test interpreter beside `fake-bd` | `bd-cache-api`, `bd-cache-store`, `sc-bd-cli`, `bd-cache-sync`, `bd-cache-model`, `sc-beads`, sc-command, sc-observability-types, clap, serde, serde_json, toml, tokio (rt-multi-thread; its `signal` feature on Windows only), signal-hook (Unix; the SIGINT/SIGTERM/SIGHUP stop) (b-8) | b |
| `sc-cron` (prototype, moves to sc-runtime) | SQLite-backed cron scheduler extracted from an earlier in-house scheduler: expression parse, next-run computation, jitter, missed-tick replay, stop check before every run, generation fencing of overlapping runs, schedule store with a rusqlite implementation. Generic job payload and error type; no caller types (ADR-BDC-0006). Sprint b-8 (ADR-CRON-0009): a hook target per row (`TargetResolver`, `Scheduler::spawn_worker_with`, REQ-CRON-0016), `Scheduler::run_due_with`, the exported child-process supervisor `sc_cron::process` (`ChildSpec`, `ChildEnv`, `TempCwd`, `supervise`; `PythonHook::with_env`; `HookOutput::stop_decision` / `run_outcome`, REQ-CRON-0018); `StopDecision::Stop` removed | cron, chrono, tokio (with process, io-util), rusqlite (bundled), async-trait, serde_json, getrandom, process-wrap (hook process group and job object), tempfile (a child's working directory), tracing | a; b (b-6, b-7, b-8) |
| `bd-cache-sync` | The bd sync on sc-cron rows in the cache file (ADR-SYNC-0008): the built-in row's run (`run_builtin`: lease, drain, every scope by its filter, the post-sync hook, the reply), `TickLease`, `Budget`, the post-sync hook runner over sc-cron's supervisor (`bd-cache.run.v1`, the environment allowlist, the caps and the backoff), `PythonSyncJob`, `sync_resolver` (sc-cron's per-row target), the one surface of the front ends: `Schedules` / `SystemSchedules` (`schedule set|show|enable|disable|clear`, `sync use-python|use-builtin`, `tick`, `cron run`, `cron run --once`, decided under the cache file's mode lock) and `execute` with a `FrontEnd` (a decoded front-end verb of the contract, its errors mapped once) and `execute_api` (a decoded command `bd-cache-api` runs, with `cache health` given the sync rows' state, ADR-BDC-0015 amendment 1), the rows' typed run history (`sync_run`), `TrustedCacheFile`, and `compose` / `compose_tuned` (the one composition root: the real `SqliteStore` + `FlockDrainLock` + `BdCli` cache of a repository with its schedule table, over one process-wide `ProjectLocks`). It sends nothing (ADR-BDC-0010). Crate-local decisions: `ADR-SYNC-*` | `bd-cache`, `bd-cache-model`, `bd-cache-store`, `bd-cache-api`, `sc-bd-cli`, `sc-cron`, `sc-beads`, tokio, async-trait, serde, serde_json, tracing, rustix (Unix only: the effective uid of the trust check; QA97R2-014) (the list is ADR-SYNC-0006 as amended by ADR-SYNC-0008 and its QA-1 amendment) | a; b (b-8) |
| `bd-cache-py` | Python package `bd_cache_rs` (maturin / PyO3, the mixed layout of ADR-PY-0006: the native module `bd_cache_rs._native`, `bd_cache_rs.run` and `bd_cache_rs.sync`) over the concrete composition with the 0.1 verbs and the 0.2 namespaces; replies as dicts, `CacheError` as one exception class. Sprint b-8: `tick()`, `schedule_*`, `sync_use_python` / `sync_use_builtin`, `ingest_scope`, `scope_announce`, `scopes_*` on the handle's own connection (`dir(Cache)` unchanged), `CODES`; the handle opened through bd-cache-sync's `compose_tuned` and the front-end verbs run through `bd_cache_sync::execute` (QA-1) | `bd-cache`, `bd-cache-store`, `sc-bd-cli`, `bd-cache-model`, `sc-beads`, `bd-cache-api`, `bd-cache-sync` (b-8), pyo3, serde, serde_json, tokio (the workspace's features: rt, rt-multi-thread, macros, time, sync) | a; b (b-4, b-8) |
| MCP server | HTTPS MCP front end over `bd-cache-api` (ADR-BDC-0009) | `bd-cache-api`, `bd-cache-sync`, sc-command (server), sc-runtime, sc-transport | later |

Acceptance runs through the core library API with the fake backend: the ported cases from
the baseline acceptance suite (44) and the bd-1.3.1 contract fixtures. The sync task's cases
from phase a went with the tick (sprint b-8); the sync is covered by the built-in run's cases
(`crates/bd-cache-sync/tests/builtin_run.rs`), which send nothing and take no sender.
`sc-cron` carries its own tests, ported from the first consumer's cron scheduler where they
apply. The end-to-end flow (`crates/bd-cache-sync/tests/e2e.rs`) runs through the real
composition (`SqliteStore`, `FlockDrainLock`, `BdCli` over a recording fake `bd`, the
built-in sync row on a scheduler) in CI, and the same flow runs against a scratch `bd`
workspace on the testbed (`docs/plans/phase-a/evidence/a-7-testbed.md`).

## Boundaries and Dependencies

Normative; CI checks it with `cargo metadata` (a-1). Allowed edges between
workspace crates (third-party edges are in the Crate Layout table):

| Crate | May depend on |
|---|---|
| `sc-beads` | none |
| `sc-bd-cli` | `sc-beads` |
| `sc-cron` | none |
| `bd-cache-model` | `sc-beads` |
| `bd-cache-store` | `bd-cache-model`, `sc-beads`, `sc-cron` (ADR-BDC-0014, sprint b-7) |
| `bd-cache` | `bd-cache-model`, `sc-beads` (never the store or `sc-bd-cli`) |
| `bd-cache-sync` | `bd-cache`, `bd-cache-store`, `bd-cache-model`, `bd-cache-api`, `sc-bd-cli`, `sc-cron`, `sc-beads` (`bd-cache-api`: ADR-SYNC-0008 as amended by sprint b-8 QA-1, the front-end verbs run here for every front end) |
| `bd-cache-py` | `bd-cache`, `bd-cache-store`, `bd-cache-model`, `sc-bd-cli`, `sc-beads`, `bd-cache-api`, `bd-cache-sync` (`bd-cache-api`: ADR-BDC-0009; `bd-cache-sync`: ADR-PY-0006, sprint b-8) |
| `bd-cache-api` | `bd-cache`, `bd-cache-model`, `sc-beads` (ADR-BDC-0009) |
| `bd-cache-cli` | `bd-cache-api`, `bd-cache-store`, `sc-bd-cli`, `bd-cache-sync`, `bd-cache-model`, `sc-beads` (ADR-BDC-0009; `cron run` reaches sc-cron only through bd-cache-sync's `SystemSchedules`, sprint b-8 QA-1) |

`bd-cache-model` does no I/O. `sc-beads`, `sc-bd-cli` and `sc-cron` depend on
no bd-cache crate, so they can move or be published on their own; the edge
`bd-cache-store` → `sc-cron` (ADR-BDC-0014) points from the cache to the
scheduler, never back.

## Architecture Decision Records

Each ADR is its own section, `## ADR-<DOMAIN>-nnnn: Title`, where `<DOMAIN>`
is the product's domain code, or the crate's domain code in
per-crate docs. ADR template: `**Status:**` (Draft, Proposed, Approved,
Active, Superseded), context, decision, and consequences. An ADR changes only
through a later ADR that names the one it amends or supersedes. Domain
code: `BDC`.

### Implementation of the repo-level ADRs (phase a)

Where each ADR is implemented and decided in detail, from the crate docs
(a-7 keeps this table current):

| ADR | Status | Implemented in |
|---|---|---|
| ADR-BDC-0001 | Approved | `bd-cache-store` (ADR-STORE-0001, 0002: scope registry, membership), `bd-cache` (ADR-CORE-0204, 0205: scoped reads, prune) |
| ADR-BDC-0002 | Approved | `bd-cache` (ADR-CORE-0201, 0203: the ready adjustment, bounded fresh ready; ADR-CORE-0206: `get` reads the bead's own entry), `bd-cache-store` (ready base; ADR-STORE-0004: its per-bead index), `bd-cache-sync` (the base is refreshed by each sync; end-to-end in `tests/e2e.rs`) |
| ADR-BDC-0003 | Approved | `bd-cache-model` (ADR-MODEL-0001, 0002: ops, patch shapes, error reasons) |
| ADR-BDC-0004 | Approved | `sc-beads` (`CacheBackend`, ADR-BEADS-0002), `sc-bd-cli` (ADR-BDCLI-0001, 0002, amended by 0004) |
| ADR-BDC-0005 | Approved | `bd-cache` (REQ-CORE-0001, 0002; ADR-CORE-0101, 0202), `bd-cache-sync` (ADR-SYNC-0003: the outage announcement, *superseded by ADR-SYNC-0008: the outage is a scope result given to the post-sync hook*; ADR-SYNC-0002: the threading it runs under) |
| ADR-BDC-0006 | Approved | `sc-cron` (ADR-CRON-0001..0006), `bd-cache-sync` (dependencies listed in the Crate Layout) |
| ADR-BDC-0007 | Approved | `sc-beads` (ADR-BEADS-0001..0004), `sc-bd-cli` (ADR-BDCLI-0001..0004) |
| ADR-BDC-0008 | Draft | reserved, not in phase a or b |
| ADR-BDC-0009 | Approved | `bd-cache-api` (sprint b-2: the request vocabulary, decoder, operations and error table; ADR-API-0001..0003 in `docs/bd-cache-api/architecture.md`); `bd-cache-cli` (sprint b-3: both command groups of `docs/bd-cache-cli/contract.md` §1–§8, the exit codes, configuration and help; ADR-CLI-0001..0004 in `docs/bd-cache-cli/architecture.md`) |
| ADR-BDC-0010 | Approved; amended by ADR-BDC-0012 | `scripts/lint_no_atm.py` and its tests, run per sprint with `--paths`; removals in sprints b-7 (the store's comments) and b-8 (the sync's messaging, phase files, stop rule and reply protocol, the `[tick]` keys and the sender port, the legacy-directory refusal); the exemption change and the CI lint gate in sprint b-9 (ADR-BDC-0012) |
| ADR-BDC-0011 | Approved | `bd-cache-store` (ADR-STORE-0006, b-7; its b-8 QA-1 amendment: the `sync_run` table and the bounded hook reads), `bd-cache-sync` (ADR-SYNC-0008, b-8, with its QA-1 amendment: the mode lock, the trust check on the opened file, the redaction, the shutdown grace period, the typed run history, one front-end surface `Schedules` / `execute`; evidence `tests/{e2e,schedule_switch,cron_rows,hook_runner,builtin_run,cron_logging}.rs` and the testbed's `tests/live.rs`), `sc-cron` (ADR-CRON-0009, b-7 and b-8), `bd-cache-cli` and `bd-cache-py` (the new verbs over `bd_cache_sync::execute`, b-8; ADR-PY-0006's QA-1 amendment; the Windows job-object and Ctrl-Break tests in `crates/bd-cache-cli/tests/tree_kill.rs`) |
| ADR-BDC-0012 | Approved; Amendments 2, 3 and 4 | `scripts/lint_no_atm.py` exemptions and the CI step, sprint b-9; Amendment 3 at the phase-end review |
| ADR-BDC-0013 | Approved | `bd-cache-model`, `sc-beads`, `sc-bd-cli`, `bd-cache-store`, the FakeBd harnesses and the callers, sprint b-7; the alert verbs' refusal of an unknown scope (amendment 1 ended), sprint b-8 |
| ADR-BDC-0014 | Approved | `sc-cron` store trait and `bd-cache-store`'s `CacheScheduleStore`, sprint b-7 |
| ADR-BDC-0015 | Approved | `bd-cache-api` models (`src/request/sync.rs`, `src/data/sync.rs`) and the store-only verbs (`src/ops/scopes.rs`); the others run over `bd-cache-sync` (`bd_cache_sync::execute` for both front ends, `src/front_end.rs`; `cache cron run` in `bd-cache-cli`'s `src/commands/cron.rs`), the CLI's rows in `src/commands/{scopes,schedule,cron,sync,tick}.rs` and the Python methods in `bd-cache-py`'s `src/phase_b.rs`; `TICK_<REFUSAL>` removed; sprint b-8 |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](records/) governs the new application.
