# Phase E plan: beads-cache as a full sc-runtime 0.7 application

Status: draft for owner review, 2026-12-22. Epic `bdc-phase-e`. Architect arch-bdc.
Intent: [intent.md](intent.md). Anchors: [anchors.json](anchors.json) (ANC-001 to ANC-025). Context: `.sc/hexide/context.md`.
Pins:
- sc-runtime `v0.7.1`: a clean install (`just new`), not a port of today's crates (owner, 2026-12-22). At planning time 0.7.1 exists as `release-candidate-v0.7.1` (e268652); E0.1 generates from the `v0.7.1` tag once it is published.
- bd `v1.4.2`, schema v74, `/v0` wire revision 2, `openapi.v0.yaml` info.version 0.1.0

Records are written after this plan, by req-author from the sc-compose template. Every existing REQ, NFR and ADR is removed and rewritten (owner, 2026-12-22). This plan names the record each wave needs, and req-author writes the records.

## 1. Shape

```
clients:   bd or bdc (bd's commands, bd's /v0 messages) → http://127.0.0.1:<port>/db/<db>@<branch>   bdc cache/daemon (admin)   python (thin /v0)
             │                                                   │             │
daemon:    /db/<db>@<branch>/v0/...  cached routes answered locally; every other spec route forwarded to bd while online   typed ops (bdc cache …, MCP)
             │                                                   │
domain:    Scopes · Pull (sync + blocker closure) · Writes → Outbox → Pusher · Conflicts · LocalIds
             │                                   │                     │
adapters:  store-sqlite (bd schema v74 + cache tables)        sc-beads::Backend ── sc-bd-cli (MVP)
                                                                                └─ sc-bd-http (remote)
runtime:   sc-runtime 0.7: DaemonBuilder, sc-config, sc-observability, sc-cron, monty-invoke
```

Generated with `just new` at `v0.7.1`, using `{"project_name":"beads-cache","db":"sqlite","mcp":true,"cron":true,"ui":"none","licence":"MIT"}`.

**Model (owner, 2026-12-23).** The cache is a reduced bd client and server speaking bd 1.4.2's `/v0` messages over a small subset of the bd store: the beads registered scopes' queries return on one Dolt branch each, plus their blockers. The agent working set (create, list, show, ready, blocked, claim, update, close, reopen, delete, deps, comments, labels) is answered from the cache, online or offline. Every other operation bd's spec defines is forwarded to bd unchanged while bd is reachable and answers 503 `db_unavailable` while it is not; an operation the spec does not define is 404 (ANC-007, REQ-BDC-1126). `bdc` offers bd's commands for the working set and can speak to the daemon or a bd host (ANC-008, REQ-BDC-1125). A scope is named `<db>@<branch>/<custom>`; its beads stay cached until the scope is removed, then drop once their pending edits are pushed (ANC-022..024, REQ-BDC-1111, REQ-BDC-1124). bd's query language is not reimplemented: `bd query` is forwarded.

## 2. Module map

| Module | Source | Fate of today's code |
|---|---|---|
| `crates/sc-beads` (published) | rewritten in place, from the records | New: async `Backend` trait, `/v0` types generated from bd's OpenAPI document, contract suite. The btit-facing traits and legacy rows stay until btit's review (D-3, 2026-12-23) decides their move to v0. |
| `crates/sc-bd-cli` (published) | rewritten on tokio, from the records | `Backend` over the bd CLI. Today's argv builders, runner and error classification are reference only. `dolt.rs`/`locks.rs` are decided at btit's review (D-3). |
| `crates/sc-bd-http` (published, new) | new | `Backend` over a remote `bd serve` `/v0`, using the shared generated types. |
| `crates/api-types` (generated) | template | `bdc cache …` operation names and request types. |
| `crates/service` (generated) | template, then new code from the records | scopes, pull, outbox, pusher, conflicts, local ids, ready and blocked (bd 1.4.2's blocked predicate, `issueops/blockedstate.go`). Today's `bd-cache` and `bd-cache-model` are reference only. |
| `crates/store-sqlite` (generated) | template + new migrations | bd v74 core tables translated from MySQL to SQLite, plus cache tables. |
| `crates/daemon` (generated) | template | `ops.rs` (typed admin ops), `bd_v0/` (bd routes), `mounts.rs` (per-database mount), `cron.rs`. |
| `crates/cli` (generated) | template | `bdc cache …`, `bdc daemon`. |
| `python/` | new | thin `/v0` client, no Rust. |
| everything else in `crates/` | — | deleted at the end of wave 4 (git history keeps them as reference; `integrate/phase-d` is abandoned, ADR-BDC-1101). |

Baseline: 67.4k src lines today. Phase E is a rewrite, not a port (ANC-020: current code is reference only). Nothing is carried over by default; the size is estimated when the design is final (owner Q23).

## 3. Seams (Rust)

> **Superseded by the wave designs.** The code in this section is the planning-time sketch. The binding signatures, contracts and tests are the DESIGNED RESULT sections of the dev beads (bdc-phase-e.waves-wave_1..4). Where this section differs (for example `Write`'s shape, local id length, the `project_mismatch` body, `DbName` vs `MountKey`), the bead wins. Do not copy code from here.

### 3.1 `sc-beads`: one async backend trait, two implementations

```rust
// crates/sc-beads/src/backend_async.rs
use crate::v0; // generated from bd 1.4.2 openapi.v0.yaml (progenitor/typify, checked in)

/// What the cache needs from a bd store. sc-bd-cli and sc-bd-http implement it.
/// Every call is bounded by `d`; an expired deadline fails before any I/O.
#[async_trait::async_trait]
pub trait Backend: Send + Sync {
    async fn context(&self, p: &ProjectRef, d: Deadline) -> Result<v0::ContextResponse, BackendError>;
    /// One page of GET /v0/beads/issues. bd has no change feed: `updated_after` is a
    /// strict, whole-second timestamp filter and `cursor` is only a paging keyset
    /// (sort=created), so Pull composes the change query itself (§3.7).
    async fn list_page(&self, p: &ProjectRef, q: &PageQuery, cursor: Option<&PageCursor>, d: Deadline)
        -> Result<Page, BackendError>;
    async fn get_many(&self, p: &ProjectRef, ids: &[BeadId], d: Deadline) -> Result<Vec<v0::IssueDetails>, BackendError>;
    async fn dependencies(&self, p: &ProjectRef, ids: &[BeadId], d: Deadline) -> Result<Vec<v0::DependencyEdge>, BackendError>;
    async fn apply(&self, p: &ProjectRef, w: &Write, d: Deadline) -> Result<Applied, BackendError>;
}

/// One outbox entry, as sent to bd. `expected` is the bd revision the local edit was based on.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Write {
    Create  { req: v0::CreateIssueRequest },              // req.id is the locally minted id
    Update  { id: BeadId, req: v0::UpdateIssueRequest, expected: Revision },
    Close   { id: BeadId, req: v0::CloseIssueRequest,  expected: Revision },
    Reopen  { id: BeadId, req: v0::ReopenIssueRequest, expected: Revision },
    Comment { id: BeadId, req: v0::AddCommentRequest },
    DepAdd  { req: v0::AddDependenciesRequest },
    Claim   { id: BeadId, actor: Actor },
    Release { id: BeadId, req: v0::ReleaseIssueRequest },
    Heartbeat { id: BeadId, actor: Actor },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Applied { Ok { revision: Option<Revision> }, AlreadyDone }

#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    /// bd's revision moved: a conflict. Carries bd's current row.
    #[error("precondition failed on {id}")]
    Precondition { id: BeadId, theirs: Box<v0::IssueDetails> },
    /// bd refused for good (validation, cycle, not_claimable, ...). Never retried.
    #[error("refused: {code}")]
    Refused { code: String, problem: Box<v0::Problem> },
    /// Offline, timeout, server 5xx/429: retry later. Safe because every Write is idempotent or guarded.
    #[error("unavailable: {0}")]
    Unavailable(String),
}
```

`sc-bd-cli` maps `expected` to its current read-check-write guard (`close_guarded` / `update_guarded`), because bd CLI writes take no revision flag. `sc-bd-http` sends `expected_version` natively, and maps 409 `precondition_failed` to `Precondition`. The legacy sync `BeadsBackend` is folded into the `sync` feature's blocking variant (D-3, REQ-BDC-1115).

### 3.2 Store: bd schema plus cache tables

`store-sqlite/migrations/0001_bd_v74.sql` translates the bd v74 core tables `issues`, `dependencies`, `labels`, `comments`, `events`, `config`, `metadata` and `child_counters` from MySQL to SQLite. Column names, nullability and defaults stay as bd has them (ANC-004). One exception: `issues.is_blocked` is omitted, because ready and blocked are calculated, never stored (D-1, REQ-BDC-1103, REQ-BDC-1114). The wire `revision` is `issues.current_revision`. `0002_cache.sql`:

```sql
CREATE TABLE cache_scopes   (db TEXT NOT NULL, name TEXT NOT NULL, filter_json TEXT NOT NULL,
                             last_ok_at TEXT, PRIMARY KEY (db, name));
CREATE TABLE cache_members  (db TEXT NOT NULL, scope TEXT NOT NULL, issue_id TEXT NOT NULL,
                             why TEXT NOT NULL CHECK (why IN ('match','blocker')),
                             PRIMARY KEY (db, scope, issue_id));
CREATE TABLE cache_outbox   (seq INTEGER PRIMARY KEY AUTOINCREMENT, db TEXT NOT NULL,
                             issue_id TEXT NOT NULL, write_json TEXT NOT NULL,
                             state TEXT NOT NULL CHECK (state IN ('pending','conflict','refused','resolved')),
                             attempts INTEGER NOT NULL DEFAULT 0, last_error TEXT, created_at TEXT NOT NULL);
-- Cross-issue order: an entry that references a locally created issue still pending waits for that Create.
CREATE TABLE cache_outbox_after(seq INTEGER NOT NULL, after_seq INTEGER NOT NULL,
                             PRIMARY KEY (seq, after_seq));
-- Dolt's conflict shape: base / ours / theirs, nothing discarded (ANC-014).
CREATE TABLE cache_conflicts(db TEXT NOT NULL, issue_id TEXT NOT NULL, outbox_seq INTEGER NOT NULL,
                             base_json TEXT, ours_json TEXT NOT NULL, theirs_json TEXT NOT NULL,
                             detected_at TEXT NOT NULL, PRIMARY KEY (db, issue_id, outbox_seq));
CREATE TABLE cache_issue_base(db TEXT NOT NULL, issue_id TEXT NOT NULL, revision TEXT NOT NULL,
                             row_json TEXT NOT NULL, PRIMARY KEY (db, issue_id)); -- last bd-confirmed row
```

Each database gets its own SQLite file (`<data>/<db>.sqlite`). Every row still carries `db`, so the same layout also works with one shared file (D-4).

### 3.3 Writes and the outbox (ANC-012)

```rust
// crates/service/src/write.rs
pub struct Writes<S> { store: S, ids: LocalIds, clock: Arc<dyn Clock> }

impl<S: Transactional + Send + Sync> Writes<S> {
    /// Applies `w` to the local row and enqueues it, in one transaction.
    /// Returns the bd-shaped response the /v0 handler serialises.
    pub async fn apply(&self, db: &DbName, w: LocalWrite) -> Result<v0::Issue, WriteError> {
        let now = self.clock.now();
        let ids = self.ids.clone();
        self.store.transaction(move |tx| Box::pin({
            let w = w.clone(); let ids = ids.clone(); let db = db.clone();
            async move {
                let (row, wire) = w.apply_local(tx, &db, &ids, now).await?; // bd's rules, local
                OutboxRow::pending(&db, &row.id, &wire, now).insert(tx).await?;
                Ok(row.into_wire())
            }
        })).await.map_err(WriteError::from)
    }
}
```

`apply_local` enforces locally the same 409 rules bd would, so stock bd clients see bd's own problems: `already_claimed`, `not_closable`, `dependency_cycle`, `precondition_failed` on a client `expected_version`. A local 409 never reaches the outbox.

The pusher is one task per database, triggered by enqueue and by sc-cron:

```rust
// crates/service/src/push.rs
pub async fn push_once<S, B>(store: &S, be: &B, db: &DbName, clock: &dyn Clock) -> Result<PushReport, PushError>
where S: Transactional + Reader<OutboxRow>, B: Backend + ?Sized {
    let mut report = PushReport::default();
    // Strict per-issue order; a blocked issue stops only its own queue.
    for entry in OutboxRow::pending_heads(store, db).await? {
        match be.apply(&db.project(), &entry.write, Deadline::after(clock, PUSH_CALL)).await {
            Ok(applied)                                   => { entry.confirm(store, applied).await?; report.pushed += 1 }
            Err(BackendError::Precondition { theirs, .. }) => { entry.to_conflict(store, *theirs, clock.now()).await?; report.conflicts += 1 }
            Err(BackendError::Refused { problem, .. })     => { entry.to_refused(store, *problem).await?; report.refused += 1 }
            Err(BackendError::Unavailable(_))              => { entry.bump(store).await?; report.deferred += 1; break } // offline: stop
        }
    }
    Ok(report)
}
```

Cross-issue order: `Writes::apply` records, in the same transaction, an `after` edge from the new entry to the pending `Create` of every locally created issue it references. References are a `DepAdd` target, a create's `parent_id` and `dependencies`, and a child id `parent.N`. `pending_heads` yields an entry only when every earlier entry for its issue, and every `after` entry, is confirmed or `resolved`. Resolving a conflict sets its entry to `resolved` (payload kept) and later pending entries for that issue are sent with theirs' revision as expected (REQ-BDC-1122). If an `after` entry ends `conflict` or `refused`, its dependants stay pending and are listed with it in `bdc cache outbox`; nothing is sent that bd would refuse as `not_found`. A bd `not_found` is never reinterpreted as retryable, so real refusals stay visible. (Gap raised by bcs, 2026-12-22.)

When `to_conflict` or `to_refused` runs, it writes a `cache_conflicts` row (base from `cache_issue_base`, ours = the local row, theirs = bd's row). The local row stays as served, because the agent decides. Writing the row emits a `Conflict` event to the hook (§3.5).

### 3.4 Local ids (decision D-2)

```rust
// crates/service/src/ids.rs
/// bd's scheme (internal/idgen/hash.go:55; domain/issue.go:1731): sha256 of
/// "title|description|creator|unix_nanos|nonce", base36, prefix "-" hash.
pub fn mint(prefix: &str, title: &str, desc: &str, creator: &str, at: Timestamp,
            known_issue_count: u64, taken: impl Fn(&str) -> bool) -> Result<BeadId, IdError> {
    let start = adaptive_length(known_issue_count + LOCAL_MARGIN).max(MIN_LOCAL_LEN);
    for len in start..=8 {
        for nonce in 0..10 {
            let id = format!("{prefix}-{}", base36_short(&sha256(title, desc, creator, at, nonce), len));
            if !taken(&id) { return Ok(BeadId::new(id)?); }
        }
    }
    Err(IdError::Exhausted)
}
```

The cache doesn't hold the whole store, so the only uniqueness check it can make locally is against rows it holds. `known_issue_count` comes from bd's stats at the last sync. One length step of margin keeps the collision probability far below bd's own 0.25 threshold. If bd still answers `already_exists`, both transports return `Precondition` with bd's existing row, so it is recorded as a conflict (D-2, REQ-BDC-1110). Child ids (`parent.N`) use the cached `child_counters`, plus a pull of the parent's children when it was not cached.

### 3.5 Conflict hook (ANC-015, D-6)

The conflict hook is an extension point for consumers, as sc-cron jobs are. The product ships no hook script and names no consumer. A consumer configures a hook job and the commands its Monty script may call; when a conflict is recorded the daemon runs that job through the same sc-invoke registry cron uses.

```rust
// crates/daemon/src/hooks.rs
/// Config `[hooks.conflict]`: any sc-invoke Job (kind "monty" or another registered kind).
pub struct HookConfig { pub conflict: Option<sc_invoke::Job>, pub commands: BTreeMap<String, Vec<String>> }

/// Host function `run(name, args, stdin)` given to Monty hook scripts. `name` must be a key in
/// `commands` (argv prefix from config); `args` are appended as argv; never a shell.
pub fn run_host(commands: BTreeMap<String, Vec<String>>) -> monty_invoke::HostFn;

/// Called after a conflict row commits. Runs the job with input
/// {db, issue_id, title, assignee, base, ours, theirs}; an error or timeout is logged, never returned.
pub async fn on_conflict(reg: &sc_invoke::Registry, cfg: &HookConfig, c: &Conflict);
```

With no `[hooks.conflict]`, recording a conflict runs nothing. A failed or timed-out hook never blocks the outbox. The first consumer's configuration lives in the agent tooling (`.sc/`), outside the product: its Monty script calls `run("atm-send", ...)` through monty-invoke and may also call `run("sc-compose", ...)` to render the message.

### 3.7 Pull: change detection over bd's list (bd 1.4.2 spec, listIssues)

bd 1.4.2 offers no change cursor. `listIssues` has `updated_after` (strictly after, truncated to the whole second, bd's clock), `id` (at most 200, exact match) and an opaque keyset `cursor` for paging in `created` order, valid only with the same filters. Pull therefore runs two queries per scope and one sweep:

```rust
// crates/sc-beads/src/backend_async.rs
pub struct PageQuery {
    pub filter: ScopeFilter,               // label/status/... as bd's listIssues parameters
    pub ids: Vec<BeadId>,                  // <= 200; empty = no id restriction
    pub updated_after: Option<String>,     // RFC 3339, bd's own updated_at, never the cache's clock
    pub all: bool,                         // all=true plus every include_* flag
}
pub struct Page { pub issues: Vec<v0::IssueWithCounts>, pub next: Option<PageCursor> } // list rows carry no revision

// crates/service/src/pull.rs
pub struct Watermark(String);           // max updated_at bd returned, per (db, scope)
impl Watermark {
    /// Bound sent to bd: one second earlier, because the bound is strict and truncated.
    pub fn bound(&self) -> String;
}
pub async fn pull_scope(b: &dyn Backend, s: &Store, scope: &Scope, d: Deadline) -> Result<PullReport, PullError>;
```

1. **Entries:** `filter = scope`, `updated_after = watermark.bound()`, paged to the end with the same filters on every page. List rows carry no revision (`IssueWithCounts`), so the change check uses `updated_at`: a listed id that is unknown locally, or whose `updated_at` differs from the stored one, or that falls in the watermark's boundary second, is fetched with `get_many` (batch get, which carries `revision`); every other listed row is skipped. Only the fetched rows are upserted, with their revision.
2. **Retention and closes:** current members by `ids` (chunks of 200), `all = true`, no scope filter, same `updated_after`, so a closed member is updated (the default listing hides closed rows). A member stays while its scope is registered, even after the scope's queries stop returning it (ANC-022); a bead leaves only through the sweep (bd deleted it) or the scope's drain (ANC-023).
3. **Deletes:** invisible to both queries. A full id sweep (`ids` of every stored row, `all = true`, no `updated_after`) runs on a cron schedule; a stored id bd no longer returns is removed, unless it has an outbox entry or an open conflict.
4. The watermark advances only after the whole traversal commits, in the same transaction as the rows.

Tests (FakeBackend implements the strict, second-truncated filter exactly as the spec states): an edit in the same second as the watermark is pulled; a label removal keeps the member (retention until scope removal); a close is seen; a delete is found only by the sweep; an aborted traversal leaves the watermark unchanged.

### 3.6 `/v0` surface (ANC-005, E06, E18)

```rust
// crates/daemon/src/bd_v0/mod.rs
pub fn mount(dbs: &Mounts) -> OpenApiRouter {
    let mut r = OpenApiRouter::new();
    for db in dbs.iter() {
        let base = format!("/db/{}", db.name); // db.name: MountKey, "<db>@<branch>" (default branch also "/db/<db>")
        r = r.route(&format!("{base}/healthz"), get(healthz))
             .route(&format!("{base}/v0/beads/context"), get(context))
             .route(&format!("{base}/v0/beads/ready"), get(ready))
             .route(&format!("{base}/v0/beads/blocked"), get(blocked))
             .route(&format!("{base}/v0/beads/issues"), get(list).post(create))
             // sc-runtime architect seam: one route per method; split `{id}` on its last ':' into id and verb.
             .route(&format!("{base}/v0/beads/issues/{{id}}"), get(issue_get).patch(issue_patch).post(issue_verb))
             .route(&format!("{base}/v0/beads/issues/{{id}}/comments"), post(comment))
             .route(&format!("{base}/v0/beads/dependencies"), get(deps))
             .route(&format!("{base}/v0/beads/dependencies:add"), post(deps_add))
             // … the other cached routes (E1.4, E2.4); everything else in bd's spec:
             .fallback(forward::fallback) // forwarded to bd, 503 db_unavailable offline, 404 if not in the spec
                          .layer(Extension(db.clone()));
    }
    r // OpenApiRouter::route keeps these out of the utoipa document; bd's spec is served at /db/<name>/v0/openapi.yaml
}

pub fn split_verb(raw: &str) -> (&str, Option<&str>) {
    match raw.rsplit_once(':') { Some((id, verb)) if !verb.is_empty() => (id, Some(verb)), _ => (raw, None) }
}
```

The context handler returns `api_version:"v0"`, `wire_revision:2`, `min_client_wire_revision:0`, the database's `project_id`, and the capability tokens of the cached operations, plus each token bd's own context reports while bd is reachable (REQ-BDC-1106). Uncached spec operations are forwarded (E1.4's `forward::fallback`, HTTP forwarder wired by E3.4); 503 `db_unavailable` when bd is unreachable; 404 for operations the spec does not define. `GET /config/issue_prefix` is not served: `bd connect` only prints a note when it fails (`cmd/bd/connect.go:419-433`), and ids are minted by the daemon. Every non-2xx is `application/problem+json` (`status`, `title`, `code`, `request_id`). That also satisfies sc-runtime's rule that 4xx bodies be JSON. A request whose `Bd-Project-Id` does not match gets 400 `project_mismatch`. An unknown query parameter gets 400 `unknown_parameter`.

## 4. Waves

Mode lite, width up to 4. Review mode by wave: wave 1 aggressive, wave 2 normal, waves 3 and 4 conservative. Task ids E0.x–E3.x below belong to waves 1–4.

### Wave 1: scaffold and contracts (serial, 1 dev)
- E0.1 Generate the workspace fresh at `v0.7.1` into `app/` beside `crates/` (a clean install; the 0.7.0 prototype is reference only), delete the widget example, and pin bd 1.4.2. Owns `app/Cargo.toml` path dependencies, the root workspace member for `crates/sc-bd-http` and its empty skeleton (filled by E3.1). sc-beads and sc-bd-cli path dependencies use `default-features = false`. Budget 2,800 lines. Commit the generated tree unmodified first, so the template diff stays reviewable.
- E0.2 `sc-beads`: add the async `Backend`, `Write`, `Applied` and `BackendError`. Generate `v0` types from the vendored `openapi.v0.yaml` and check them in, with a `just v0-regen` diff check. Keep the btit traits unchanged. `Write` is a public enum with `validate()`; `classify_problem` maps a problem body to `BackendError`. Runs after E0.1 (it edits `app/Justfile`). FakeBackend fault builders and call log, `ScopeFilter::{from_query,to_query}`, root re-exports, generated `defined_ops.rs`. Budget 1,820.

**Worked test (E0.2)**, deterministic, no I/O:
```rust
#[tokio::test]
async fn fake_backend_reports_precondition_with_theirs() {
    let be = FakeBackend::with_issue(issue("bc-a1", "open", rev(7)));
    let w = Write::Close { id: id("bc-a1"), req: close_req("me"), expected: rev(6) };
    let err = be.apply(&proj(), &w, Deadline::never()).await.unwrap_err();
    match err { BackendError::Precondition { theirs, .. } => assert_eq!(theirs.revision, "7"), e => panic!("{e:?}") }
}
```

### Wave 2: read path (parallel, 4 devs)
- E1.1 `store-sqlite`: the v74 tables and cache tables, `StorageRow` impls, and the ready/blocked queries, written from bd 1.4.2's blocked predicate. Defines `MountKey` and `Backends`. `DbFiles::get_background`, `bdc.reachable` key. Budget 1,970.
- E1.2 `sc-bd-cli` on tokio: a new bounded runner on `tokio::process` implementing `Backend`, with today's `bounded.rs`, `runner.rs`, `argv.rs` and `cache.rs` as reference only. Contract suite against `FakeBd`. New code lives under `sc_bd_cli::v0`; the old modules stay behind the default `sync` feature until E3.4. Runs E0.2's `run_contract` through a FakeBd harness. Budget 1,290.
- E1.3 Pull (§3.7): entries and exits queries, id sweep, and the blocker closure: every bead that blocks a member transitively, each held issue's parent chain, and the children behind a waits-for gate, marked `why='blocker'`. Today's `bd-cache/src/sync.rs` is reference only. `drain` here is the only drain. Writes `bdc.reachable` on pull. Owns `service/src/lib.rs` in wave 2 (declares only `pull`). Budget 815.
- E1.4 `/v0` reads: per-branch mounts (`/db/<db>@<branch>`), context, healthz, ready, blocked, issues list/get, related, dependencies, the problem body, the project-id check, the forwarding fallback and the spec drift test. (bd's query language is not reimplemented; `issues:query` is forwarded.) Builds the `Backends` map, owns the daemon config module and daemon lib.rs in wave 2, and adds `Mount::project_ref()`; a non-main branch on the CLI transport fails at startup. Budget 2,170.

**Worked test (E1.3)**, blocker closure:
```rust
#[tokio::test]
async fn pull_adds_out_of_scope_blockers_transitively() {
    // a (in scope) <-blocks- b (out of scope) <-blocks- c (out of scope)
    let be = FakeBackend::new()
        .issue(issue_l("bc-a", &["team"])).issue(issue("bc-b")).issue(issue("bc-c"))
        .dep("bc-a", "bc-b", "blocks").dep("bc-b", "bc-c", "blocks");
    let store = mem_store().await;
    pull(&store, &be, &db("p"), &scope("team", labels_all(["team"])), &ManualClock::at(T0)).await.unwrap();
    assert_eq!(members(&store, "team").await, vec![("bc-a", Match), ("bc-b", Blocker), ("bc-c", Blocker)]);
}
```

### Wave 3: write path (order E2.1 → E2.3 → E2.2 → E2.4)
- E2.1 `Writes::apply` and the local rules for create, batch create, patch, close, batch close, reopen, comment, dep add/remove, claim, claim-next, release, heartbeat and delete (tombstoned until bd confirms). Local ids (§3.4). Owns `service/src/lib.rs` in wave 3. Budget 1,090.
- E2.2 Outbox and pusher (§3.3), triggered by enqueue and by sc-cron. Strict per-issue order, stop on `Unavailable`. Schedules pull, sweep, drain and idle close through `DbFiles::get_background`; writes `bdc.reachable` on push. A refused claim becomes a claim conflict that keeps the local claim (REQ-BDC-1128). Budget 760.
- E2.3 Conflicts: `cache_conflicts`, `cache_issue_base`, and admin ops `bdc cache conflicts list|show|resolve --ours|--theirs|--merged <file>`. The conflict hook extension point: `HookConfig`, `run_host`, `on_conflict` (§3.5); no shipped hook script. Budget 555.
- E2.4 `/v0` writes wired to `Writes`, with bd's 409 vocabulary. Budget 615.

**Worked test (E2.2)**, offline then conflict, keeping both:
```rust
#[tokio::test]
async fn offline_write_is_kept_then_conflict_keeps_both_copies() {
    let (store, be, clock) = (seeded_store(issue("bc-a", "open", rev(3))).await, FakeBackend::offline(), ManualClock::at(T0));
    writes(&store, &clock).apply(&db("p"), patch_title("bc-a", "ours")).await.unwrap();
    assert_eq!(push_once(&store, &be, &db("p"), &clock).await.unwrap().deferred, 1);
    let be = FakeBackend::with_issue(issue_titled("bc-a", "theirs", rev(4)));        // bd moved meanwhile
    assert_eq!(push_once(&store, &be, &db("p"), &clock).await.unwrap().conflicts, 1);
    let c = conflict(&store, "bc-a").await;
    assert_eq!((c.base.title, c.ours.title, c.theirs.title), ("orig".into(), "ours".into(), "theirs".into()));
    assert_eq!(served_title(&store, "bc-a").await, "ours"); // nothing discarded, local still served
}
```

### Wave 4: remote, clients and cutover (order E3.1 → E3.2 → E3.3 → E3.4)
- E3.1 `sc-bd-http`: `V0Client` (sync to bd, `bdc` commands, raw `forward`) and `Backend` over `/v0` with the shared types, `expected_version`, 429/`Retry-After`, a token from the environment. Runs E0.2's `run_contract` through a scripted HTTP harness; Delete and DepRemove with their already-done mappings; `forward` passes headers through and never stamps `Bd-Project-Id`. Budget 1,040.
- E3.2 `bdc` CLI: bd's commands for the agent working set over `V0Client` (REQ-BDC-1125); `bdc cache scopes add <db>@<branch>/<custom> --query … | remove` (drains), `sync|outbox|conflicts`, `bdc daemon`. Python thin client. `parse_query` delegates to `ScopeFilter::from_query`. Budget 1,920.
- E3.3 End-to-end, plus `bdc --json` parity with bd's corpus: a real `bd 1.4.2` runs `bd connect` against the daemon and drives the MVP commands. Corpus replay of `create`, `show`, `list`, `ready`, `update`, `close`, `reopen`, `dep_add` and `dep_list` against our `/v0` output (`Issue`, `Dependency`, `Comment` share bd's structs). Owns `TestApp`; an unforwardable `bd query` expects 503 `db_unavailable`.
- E3.4 HTTP backend and forwarder selected for remote mounts; MCP turned on. Move `app/` into the root and delete the old crates, sc-beads' and sc-bd-cli's `sync`-gated modules and the `sync` feature; rewrite the `tools/v0-codegen` paths and move the `v0-regen` recipe. Budget: 165 added lines; at least 40,000 lines deleted.

**Worked test (E3.3)**, fixed inputs, no timing:
```rust
#[tokio::test]
async fn bd_connect_handshake_accepts_mount() {
    let d = TestDaemon::start(mounts(["p"])).await;           // in-process, ephemeral port, no sleeps
    let ctx: v0::ContextResponse = d.get("/db/p/v0/beads/context").await.json();
    assert_eq!((ctx.api_version.as_str(), ctx.wire_revision, ctx.min_client_wire_revision), ("v0", 2, 0));
    assert!(ctx.capabilities.contains(&"issues.create".into()));
    let r = d.get_with("/db/p/v0/beads/ready", [("Bd-Project-Id", "other")]).await;
    assert_eq!((r.status(), r.problem().code.as_deref()), (400, Some("project_mismatch")));
}
```

## 5. Records (the complete phase E set)

Process (ANC-019, owner): every record is written by the req-author agent from the sc-compose template, judged with judge-jev (0.12.14+) against Raptor `integration/judge-jev`, and Raptor-compliant. Records are never edited into shape. If a record fails, req-author writes it again. Every pre-phase-E REQ, NFR and ADR is removed in the same PR that adds this set. The earlier draft branch `docs/phase-e-initial-records` is superseded: its ids map to different topics below, and it cites the retired ANC-E ids. Each record cites the locked anchors (ANC-001 to ANC-025), plus the plan section or decision named here, as its source.

| Id | Title | Source |
|---|---|---|
| REQ-BDC-1101 | Workspace generated from the sc-runtime v0.7.1 template | ANC-001, ANC-020 |
| REQ-BDC-1102 | bd 1.4.2 is the pinned bd version | ANC-003 |
| REQ-BDC-1103 | Store schema matches bd v1.4.2 (v74); no BD-CACHE v3 migration | ANC-004 |
| REQ-BDC-1104 | Daemon serves bd's /v0 API; stock bd connect accepts it | ANC-005 |
| REQ-BDC-1105 | One mount root per Dolt database and branch with the Bd-Project-Id check; one daemon per bd/Dolt server | ANC-006, ANC-016, ANC-025 |
| REQ-BDC-1106 | Capabilities: cached operations plus bd's while online | ANC-007, §3.6 |
| REQ-BDC-1107 | bdc command surface: cache, daemon and bd-compatible client commands | ANC-008 |
| REQ-BDC-1108 | Cached /v0 writes commit locally and return without contacting bd | ANC-012, §3.3 |
| REQ-BDC-1109 | Outbox delivery: per-issue order, cross-issue after edges, retry only when unavailable | ANC-012, ANC-014, §3.3 |
| REQ-BDC-1110 | Locally minted bd-compatible ids, never remapped; a collision is a conflict | §3.4, D-2 |
| REQ-BDC-1111 | Cache holds registered scopes' beads and their blockers until the scope is removed | ANC-013, ANC-021, ANC-022 |
| REQ-BDC-1112 | Conflicts stored as base/ours/theirs and resolved by ours, theirs or merged | ANC-014, §3.3 |
| REQ-BDC-1113 | Recording a conflict runs the configured Monty conflict hook | ANC-015, §3.5 |
| REQ-BDC-1114 | Ready and blocked computed at read time; no materialized state | ANC-017 |
| REQ-BDC-1115 | sc-beads backend trait: async default, blocking only behind feature `sync` | ANC-009, ANC-010, §3.1 |
| REQ-BDC-1116 | sc-bd-cli implements the backend trait over the bd CLI; default transport | ANC-009, ANC-011 |
| REQ-BDC-1117 | sc-bd-http implements the backend trait over a remote bd serve; used only when configured | ANC-009, ANC-011 |
| REQ-BDC-1118 | Python bindings are a thin /v0 HTTP client | §2, task E3.2 |
| REQ-BDC-1119 | MCP tools generated from the typed admin operation list | task E3.4 |
| REQ-BDC-1121 | Outbox after-edges to pending local creates, recorded in the write's transaction | ANC-012, §3.3 (gap found in the cross-record review) |
| REQ-BDC-1122 | Outbox entries after a conflict is resolved: state resolved, later entries rebased | ANC-012, ANC-014, §3.3 (cross-record review) |
| REQ-BDC-1120 | Per-database SQLite file, opened on first use, closed after 1 h idle, reopened on the next request | D-4 (bdc-phase-e.1, decided) |
| REQ-BDC-1123 | An offline claim stands locally; bd's later refusal is a claim conflict (REQ-BDC-1128) | D-1, owner 2026-12-23 |
| REQ-BDC-1128 | A refused claim is a conflict (base, ours, theirs); the local claim stays and the conflict hook runs | ANC-012, ANC-014, owner 2026-12-23 |
| NFR-BDC-1101 | Cached reads and writes are answered from the local store without waiting on bd | ANC-012 |
| REQ-BDC-1124 | Registering and removing a named scope | ANC-022, ANC-023, ANC-024 |
| REQ-BDC-1125 | bdc client: bd-compatible commands over bd's HTTP messages | ANC-008, ANC-025 |
| REQ-BDC-1126 | Forwarding uncached /v0 operations to bd; 503 db_unavailable offline; 404 outside the spec | ANC-007 |
| REQ-BDC-1127 | A forwarded write leaves no local row and no outbox entry | ANC-007 |
| NFR-BDC-1102 | An acknowledged write survives a daemon crash; after restart its outbox entry is handled under REQ-BDC-1109 for its preserved state | ANC-012, §3.3 |
| NFR-BDC-1103 | Tests are deterministic: controlled inputs, no sleeps, real time or load | intent.md, user CLAUDE.md |
| ADR-BDC-1101 | Regenerate on the sc-runtime 0.7 scaffold; current code reference only; phase D abandoned | ANC-001, ANC-002, ANC-020 |
| ADR-BDC-1102 | Serve bd /v0 on per-database mounts; BDP deferred | ANC-005, ANC-006, ANC-016, ANC-018 |
| ADR-BDC-1103 | Local source of truth with a transactional outbox | ANC-012 |
| ADR-BDC-1104 | Dolt-shaped conflicts | ANC-014 |
| ADR-BDC-1105 | CLI transport first, HTTP only for a remote server, never supervise bd serve | ANC-011 |
| ADR-BDC-1106 | Three published backend crates shared with btit; async with a `sync` feature | ANC-009, ANC-010 |
| ADR-BDC-1107 | Conflict hook as a consumer extension point (like cron); the product ships no hook and names no consumer | ANC-015, carries ADR-BDC-0010 forward (D-6, bdc-phase-e.2, decided 2026-12-22) |

REQ-1115 to 1117 and ADR-1106 are written now. btit's architect reviews them on 2026-12-23, and any change is a req-author rewrite. D-4 and D-6 are decided; REQ-BDC-1113, REQ-BDC-1120 and ADR-BDC-1107 are rewritten from the new briefs.

## 6. Upstream (sc-runtime architect)

- U-1: sc-runtime documents a Monty messaging host (`docs/sc-cron/monty-generated-example.md`) that is not implemented at `v0.7.0` or `v0.7.1`. We do not depend on it: §3.5 gives hook scripts a generic `run` host function over configured commands.
- Settled 2026-12-22: `:verb` routing, bd bodies, reserved paths, spec separation, SSE drain. No supervision request (ANC-011).

## 7. Size estimate (preliminary, set firm at wave cut)

| | lines |
|---|---|
| Rewritten (sc-beads, sc-bd-cli, service, store, daemon) | estimated when the design is final (owner Q23) |
| New: `/v0` handlers 4k, store 2.5k, outbox and pusher 1.5k, conflicts and hook 1k, blocker closure 0.5k, ids 0.3k, sc-bd-http 2.5k, admin and CLI 1k | about 13k |
| Generated template code kept | about 3k |
| **Total** | **about 38k src (−44% from 67.4k)** |

## 8. Risks

- **Local ids with a partial view** (D-2).
- **Claims while offline:** claim is arbitrated by bd. A local claim that bd later refuses becomes a conflict (D-1).
- **Translating bd's MySQL schema to SQLite:** generated columns and JSON functions need care. Mitigation: E1.1 maps each column against `bd schema` output.
- **Corpus covers CLI `--json` output, not HTTP:** the end-to-end test in E3.3 drives real `bd connect`, to cover the HTTP shape too.

## 9. Owner decisions (decided 2026-12-22)

- **D-1 Offline claim.** "if claim succeeds offline, we move on. bd ready is a calculated number, not saved to db." A local claim is final locally and is pushed like any write; a later bd refusal follows the normal refused/conflict path. Ready and blocked are computed at read time from issues and dependencies. The store has no materialized ready or blocked state (bd's `is_blocked` column is not used for answers).
- **D-2 Colliding local id.** "(a) conflict". Both copies are kept and the agent resolves.
- **D-3 One crate API for btit and bdc.** "btit will use same crates/api we create. if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags. I expect both bdc and btit to use async (tokio) calls." The default is the async `Backend`. A blocking variant exists only behind a `sync` feature, named and shaped as sc-storage's `sync` feature is (sc-runtime 0.5 renamed `blocking` to `sync`). The legacy sync `BeadsBackend` is folded into that variant, not kept as a second API. `dolt.rs`/`locks.rs` stay only if btit's async use needs them, decided with btit.
- **D-4 SQLite files.** One file per Dolt database, opened on first use and closed after an idle period. Of 30–50 databases, only the 5–10 active ones hold a writer thread and reader lanes. The daemon's own state (sc-cron schedules, mount registry) lives in a separate `daemon.sqlite`. Decided 2026-12-22: close after 1 h idle; the next request reopens it (an open is a file open plus migration check, milliseconds).
- **D-6 Messaging in the product** (decided 2026-12-22): the conflict hook is a consumer extension point like cron (§3.5). The product ships no hook and keeps ADR-BDC-0010; the first consumer's hook calls atm-send through monty-invoke, and may call sc-compose.
- **D-7 /v0 write outside every scope** (decided 2026-12-22, option (a): "aren't we keeping everything in the cache until the work is complete?"; bead bdc-phase-e.16) | (a) a bead with a pending outbox entry or an open conflict counts as a member until confirmed | (a); (b) 422 reject; (c) drop the local row once delivered. REQ-BDC-1111 is held until answered; E1.3 implements (a) unless the owner rules otherwise.
- **Q13 btit architect** (open) | owner names them 2026-12-23
- **D-5 Phase length.** "4 waves is acceptable 1-4." Waves are numbered 1–4.
