//! The built-in sync run (REQ-BDC-0703 as amended, REQ-BDC-0720, 0722, 0727; ADR-SYNC-0008).
//!
//! [`run_builtin`] is the one Rust code of the built-in row: `cron run`,
//! `cron run --once`, `bdc cache tick` and `PyO3` `Cache.tick()` all call it.
//! Steps, each logged as one structured event with the row, the `run_id` and
//! the outcome:
//!
//! 1. **lease**: [`TickLease::take`]; a live lease held elsewhere (or the
//!    cache still held by a step sc-cron timed out) makes the run do nothing
//!    and reply `skipped: "in_flight"` (REQ-BDC-0722);
//! 2. **drain**, with the sync deadline ([`Budget`]);
//! 3. **scope**: each registered scope is synced by its filter
//!    (ADR-BDC-0013), rows stored through the strict decoder, all or nothing
//!    per scope, the newer-row guard kept; an unreachable bd is an `outage`
//!    result and the scope's rows stay as they were (ADR-BDC-0005); a scope
//!    not started before the sync deadline, or after a stop, is `skipped`;
//! 4. **hook**: the post-sync hook, when one is named and not backed off,
//!    with at least `hook_reserve_ms` left (REQ-BDC-0727); no write
//!    transaction and no drain lock is held while it runs. The escalations
//!    it is offered are marked offered (`first_offered_at`) only when it is
//!    about to launch;
//! 5. **reply**: the lease is released and the reply returned.
//!
//! The drain, the scope syncs and the request are steps of a run that holds
//! the lease: each takes `&TickLease`, so none runs without it
//! (ADR-SYNC-0008). The blocking parts run on tokio's blocking pool with the
//! cache's mutex held; the hook runs on the async side with the mutex free,
//! so an aborted run drops the hook's supervisor and kills its process tree,
//! and the lease guard's drop releases the lease.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use bd_cache::Cache;
use bd_cache_model::{
    CacheError, CacheStore, DrainBudget, DrainLock, DrainReport, HARD_MARGIN, LeaseHolder, RunId,
    Scope, Seq, SyncCause, TickRunReason,
};
use sc_beads::{CacheBackend, Clock, Deadline, Timestamp};
use serde::Serialize;
use serde_json::Value;

use super::control::{Budget, StopFlag};
use super::hook::{
    Cut, DrainSummary, HookSuccess, MAX_ESCALATIONS_OFFERED, MAX_HOOK_REQUEST_BYTES, RequestParts,
    ScopeError, ScopeOutcome, ScopeResult, build_request, hook_failed, next_attempt, run_hook,
};
use super::lease::{LeaseTaken, TickLease, hold, hold_within};
use super::payload::{BuiltinPayload, PostSyncHook};
use super::trust::TrustedCacheFile;
use bd_cache_model::SyncRow;

/// A cache shared by a run's blocking parts, its lease guard and its host.
///
/// A poisoned mutex is `STORE_FAILED` on every command path ([`lock_shared`],
/// `lease::hold`). The cache is not used after a panic. `join_idle` treats a
/// poisoned mutex as not held, so a waiter does not block forever, and the
/// next command still refuses it. A lease drop does not write through a
/// poisoned guard; the row stays until `expires_at`.
pub type SharedCache<S, L, B> = Arc<Mutex<Cache<S, L, B>>>;

/// Locks `shared`. A poisoned mutex is `STORE_FAILED`.
///
/// # Errors
///
/// `BD_CACHE.STORE_FAILED` when a previous run panicked while holding the cache.
pub fn lock_shared<S, L, B>(
    shared: &SharedCache<S, L, B>,
) -> Result<MutexGuard<'_, Cache<S, L, B>>, CacheError>
where
    S: CacheStore,
    L: DrainLock,
    B: CacheBackend,
{
    shared.lock().map_err(|error| {
        CacheError::store_failed(
            "the cache mutex was poisoned by a panic in an earlier run; restart the process",
            PoisonedCache(error.to_string()),
        )
    })
}

#[derive(Debug)]
struct PoisonedCache(String);

impl std::fmt::Display for PoisonedCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PoisonedCache {}

/// What a run knows besides its payload.
#[derive(Clone)]
pub struct RunContext {
    /// The row that runs, for the logs and the reply.
    pub row: SyncRow,
    /// One period of the row at this run (REQ-BDC-0727), for the hook's backoff.
    pub period: Option<Duration>,
    /// The cache file the run opened (the hook's `BD_CACHE_PATH`, and the
    /// trust check's subject).
    pub cache_path: PathBuf,
    /// The beads directory given to the hook (`BEADS_DIR`), when set.
    pub beads_dir: Option<PathBuf>,
    /// The repository root (the hook request's `repo_root`, where the hook
    /// opens its own `Cache`).
    pub repo_root: PathBuf,
    /// Set on a signal: the run starts no further step (and no hook).
    pub stop: StopFlag,
    /// Set to kill a running hook with its tree at once. `tick` passes its
    /// `stop` flag here; `cron run` passes a flag of its own, set only when
    /// the shutdown timeout expires (REQ-BDC-0730).
    pub kill: StopFlag,
    /// Test seam, never set in production: set to cut a running hook as if
    /// its deadline had come (the same cut as the real timer), so a test
    /// fires the deadline after a readiness handshake instead of racing a
    /// short wall-clock budget against the hook's start.
    #[doc(hidden)]
    pub expire: StopFlag,
    /// Process id written into the lease. An on-demand tick uses the client
    /// `bdc` pid, so a second process reports that holder (REQ-BDC-0722).
    pub holder_pid: u32,
    /// Set when the client that started this run has gone. The lease is then
    /// left until `expires_at` instead of being deleted when `bd` returns.
    pub client_gone: Arc<AtomicBool>,
    /// The daemon's shared database. Cloning it does not open a file. The
    /// committed lease is read through its reader pool. `None` when the run
    /// has no shared database.
    pub lease_db: Option<sc_runtime_db_sqlite::SharedDb>,
}

impl RunContext {
    /// The context of an on-demand tick of the built-in row's code
    /// (`bdc cache tick`, `Cache.tick()`) over `files`: no period, and a
    /// signal both stops it and kills its hook at once.
    #[must_use]
    pub fn on_demand(files: &super::job::SyncFiles, stop: StopFlag) -> Self {
        Self {
            row: SyncRow::Builtin,
            period: None,
            cache_path: files.cache_path.clone(),
            beads_dir: files.beads_dir.clone(),
            repo_root: files.repo_root.clone(),
            kill: stop.clone(),
            stop,
            expire: StopFlag::new(),
            holder_pid: std::process::id(),
            client_gone: Arc::new(AtomicBool::new(false)),
            lease_db: None,
        }
    }
}

/// How a built-in run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// It ran every step (a scope or the hook may still have failed).
    Ok,
    /// Another run held the lease; nothing ran.
    Skipped,
    /// A stop flag ended it early.
    Stopped,
}

/// What the hook step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookStep {
    /// The row names no hook.
    None,
    /// Backed off after consecutive failures (REQ-BDC-0727).
    BackedOff,
    /// It ran and answered `ok: true`.
    Ok,
    /// It failed: `error` holds the `TICK_RUN_FAILED`.
    Failed,
    /// The run was stopped before the hook.
    Skipped,
}

/// The hook step of a built-in run's reply.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HookReport {
    /// What the step did.
    pub status: HookStep,
    /// The hook's `module:function`, when one is named.
    pub module: Option<String>,
    /// Escalations offered.
    pub offered: usize,
    /// Escalations left out of the request.
    pub escalated_remaining: u64,
    /// The hook's result.
    pub result: Option<Value>,
    /// The hook's stderr, redacted and cut to 8 KiB.
    pub stderr: Option<String>,
    /// The `TICK_RUN_FAILED` of a failed hook, as the contract's error
    /// object (`bd-cache-api`'s); the run's own reply is still `ok: true`
    /// (REQ-BDC-0729).
    pub error: Option<Value>,
    /// When the hook is next called, while backed off.
    pub next_attempt_at: Option<Timestamp>,
}

impl HookReport {
    fn none(module: Option<String>, status: HookStep) -> Self {
        Self {
            status,
            module,
            offered: 0,
            escalated_remaining: 0,
            result: None,
            stderr: None,
            error: None,
            next_attempt_at: None,
        }
    }
}

/// The public view of a lease holder: REQ-BDC-0729's keys only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HolderView {
    /// The holder's process id.
    pub pid: u32,
    /// The holder's host.
    pub host: String,
    /// When the lease expires.
    pub expires_at: Timestamp,
}

impl From<&LeaseHolder> for HolderView {
    fn from(h: &LeaseHolder) -> Self {
        Self {
            pid: h.pid,
            host: h.host.clone(),
            expires_at: h.expires_at.clone(),
        }
    }
}

/// The reply of a built-in run (REQ-SYNC-0001 as amended): every step,
/// from the lease to the hook.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuiltinReply {
    /// The run's id; also in the lease row and the hook request.
    pub run_id: RunId,
    /// The row that ran.
    pub row: SyncRow,
    /// How it ended.
    pub outcome: RunStatus,
    /// `in_flight` when another run held the lease.
    pub skipped: Option<&'static str>,
    /// The live holder of a skipped run (pid, host, expiry), when known.
    pub holder: Option<HolderView>,
    /// The expired holder this run took the lease over from.
    pub took_over: Option<HolderView>,
    /// The drain.
    pub drain: Option<DrainReport>,
    /// Each scope's result.
    pub scopes: Vec<ScopeResult>,
    /// The hook step.
    pub hook: HookReport,
}

/// A `CacheError` as the contract's error object (`bd-cache-api`'s, one
/// conversion for every front end, REQ-BDC-0729).
pub(crate) fn error_object(e: &CacheError) -> Value {
    bd_cache_api::ApiError::from(e).to_json()
}

/// Runs `f` on tokio's blocking pool; a panic there is a store error.
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CacheError> + Send + 'static,
) -> Result<T, CacheError> {
    tokio::task::spawn_blocking(f).await.map_err(|error| {
        CacheError::store_failed(
            "a blocking step of the run panicked or was cancelled",
            error,
        )
    })?
}

/// A hook request's body and the escalations it offers.
struct HookRequest {
    body: Vec<u8>,
    escalations: Vec<Seq>,
}

/// Everything the blocking first half hands the hook step.
struct Prepared {
    lease: TickLease,
    reply: BuiltinReply,
    clock: Arc<dyn Clock>,
    budget: Budget,
    request: Option<HookRequest>,
}

/// Runs the built-in row once as run `run_id` (module docs).
///
/// # Errors
///
/// A store error, or an error of the cache that is not a backend failure; a
/// backend failure is a scope result, and a hook failure is in
/// [`HookReport::error`]. The lease is released on every path.
pub async fn run_builtin<S, L, B>(
    cache: &SharedCache<S, L, B>,
    payload: &BuiltinPayload,
    ctx: &RunContext,
    run_id: RunId,
) -> Result<BuiltinReply, CacheError>
where
    S: CacheStore + 'static,
    L: DrainLock + 'static,
    B: CacheBackend + 'static,
{
    let committed = if cache.try_lock().is_err() {
        read_committed_lease(ctx.lease_db.as_ref()).await?
    } else {
        None
    };
    let prepared = {
        let shared = Arc::clone(cache);
        let payload = payload.clone();
        let ctx = ctx.clone();
        blocking(move || prepare(&shared, &payload, &ctx, run_id, committed)).await?
    };
    let mut prepared = match prepared {
        Ok(ready) => ready,
        Err(mut skipped) if skipped.skipped == Some(NEED_LEASE) => {
            let holder = read_committed_lease(ctx.lease_db.as_ref()).await?;
            skipped.skipped = Some("in_flight");
            skipped.holder = holder.as_ref().map(HolderView::from);
            return Ok(*skipped);
        }
        Err(skipped) => return Ok(*skipped),
    };
    let outcome = match (&payload.hook, prepared.request.take()) {
        (Some(hook), Some(request)) if !ctx.stop.is_stopped() => {
            call_hook(
                cache,
                hook,
                &prepared,
                ctx,
                &request.body,
                request.escalations,
            )
            .await
        }
        _ => None,
    };
    if outcome.is_none() && payload.hook.is_some() && prepared.reply.hook.status == HookStep::Ok {
        prepared.reply.hook.status = HookStep::Skipped;
        prepared.reply.hook.offered = 0;
        prepared.reply.outcome = RunStatus::Stopped;
    }
    let shared = Arc::clone(cache);
    let period = ctx.period;
    let row = ctx.row;
    blocking(move || finish(&shared, prepared, outcome, period, row)).await
}

/// The trust check, the offered marks, then the hook, killed at the hook
/// deadline or on the run's kill flag. `None` when the run was stopped
/// before the hook launched (nothing marked offered).
async fn call_hook<S, L, B>(
    cache: &SharedCache<S, L, B>,
    hook: &PostSyncHook,
    prepared: &Prepared,
    ctx: &RunContext,
    request: &[u8],
    offered: Vec<Seq>,
) -> Option<Result<HookSuccess, CacheError>>
where
    S: CacheStore + 'static,
    L: DrainLock + 'static,
    B: CacheBackend + 'static,
{
    let lease = &prepared.lease;
    let run_id = lease.run_id();
    let trusted = match TrustedCacheFile::check(&ctx.cache_path) {
        Ok(t) => t,
        Err(e) => {
            return Some(Err(hook_failed(
                run_id,
                TickRunReason::Untrusted,
                None,
                String::new(),
                e.to_string(),
            )));
        }
    };
    if ctx.stop.is_stopped() {
        return None;
    }
    // Offered means handed to a hook that launches: marked now, never at prepare.
    let marked = {
        let shared = Arc::clone(cache);
        blocking(move || hold(&shared)?.mark_offered(&offered)).await
    };
    if let Err(e) = marked {
        return Some(Err(e));
    }
    let left = prepared.budget.hook_deadline().remaining(&*prepared.clock);
    let kill = ctx.kill.clone();
    let test_cut = ctx.expire.clone();
    let expiry = async move {
        tokio::select! {
            () = tokio::time::sleep(left) => Cut::Deadline,
            () = test_cut.wait() => Cut::Deadline,
            () = kill.wait() => Cut::Kill,
            // `SIGTERM` and Ctrl-Break set the process flag, not this run's
            // kill flag. The cut is the same: the hook's tree dies, then
            // `finish` calls `TickLease::release`.
            () = process_shutdown() => Cut::Kill,
        }
    };
    Some(
        run_hook(
            hook,
            trusted,
            ctx.beads_dir.as_deref(),
            run_id,
            request,
            expiry,
        )
        .await,
    )
}

/// Completes when this process was asked to stop (`SIGTERM` or Ctrl-Break).
///
/// The cron hook's kill flag is local to the run. The daemon's handler stores
/// the request on [`sc_bd_cli::shutdown`], and that is what ends the hook so
/// [`TickLease::release`](crate::lease::TickLease::release) can delete the holder
/// before the process exits.
async fn process_shutdown() {
    loop {
        if sc_bd_cli::shutdown::requested().is_some() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The committed lease row, read through the shared reader pool.
///
/// The holder of a tick keeps the cache mutex for the whole `bd` call. A
/// second tick still sees the live row (REQ-BDC-0722) without opening another
/// file. A read that fails is `STORE_FAILED`, not "no lease".
async fn read_committed_lease(
    db: Option<&sc_runtime_db_sqlite::SharedDb>,
) -> Result<Option<LeaseHolder>, CacheError> {
    let Some(db) = db else {
        return Ok(None);
    };
    use sc_runtime_db_sqlite::SqlReader;
    use sc_storage::{StorageValue, Transactional};
    let rows = db
        .transaction(|tx| {
            Box::pin(async move {
                SqlReader::query(
                    tx,
                    "SELECT run_id, pid, host, expires_at FROM tick_lease WHERE id = 1",
                    &[],
                )
                .await
            })
        })
        .await
        .map_err(|error| CacheError::store_failed("read the tick lease", error))?;
    let Some(row) = rows.into_iter().next() else {
        return Ok(None);
    };
    let mut columns = row.into_iter();
    let (
        Some(StorageValue::Text(run_id)),
        Some(StorageValue::Integer(pid)),
        Some(StorageValue::Text(host)),
        Some(StorageValue::Text(expires_at)),
    ) = (
        columns.next(),
        columns.next(),
        columns.next(),
        columns.next(),
    )
    else {
        return Err(CacheError::store_failed(
            "read the tick lease",
            std::io::Error::other(
                "the tick_lease row did not have run_id, pid, host and expires_at",
            ),
        ));
    };
    let expires_at = Timestamp::parse(&expires_at)
        .map_err(|error| CacheError::store_failed("read the tick lease expiry", error))?;
    if expires_at.unix() <= sc_beads::SystemClock.now_utc().unix() {
        return Ok(None);
    }
    let run_id = RunId::new(run_id)
        .map_err(|error| CacheError::store_failed("read the tick lease run id", error))?;
    let pid = u32::try_from(pid)
        .map_err(|error| CacheError::store_failed("read the tick lease pid", error))?;
    Ok(Some(LeaseHolder {
        run_id,
        pid,
        host,
        expires_at,
    }))
}

/// Steps 1 to 3 and the hook's request, with the cache's mutex held.
const NEED_LEASE: &str = "need_lease";

fn prepare<S, L, B>(
    shared: &SharedCache<S, L, B>,
    payload: &BuiltinPayload,
    ctx: &RunContext,
    run_id: RunId,
    committed: Option<LeaseHolder>,
) -> Result<Result<Prepared, Box<BuiltinReply>>, CacheError>
where
    S: CacheStore + 'static,
    L: DrainLock + 'static,
    B: CacheBackend + 'static,
{
    let module = payload.hook.as_ref().map(PostSyncHook::target);
    let mut reply = BuiltinReply {
        run_id: run_id.clone(),
        row: ctx.row,
        outcome: RunStatus::Ok,
        skipped: None,
        holder: None,
        took_over: None,
        drain: None,
        scopes: Vec::new(),
        hook: HookReport::none(module, HookStep::None),
    };
    let skip = |mut reply: BuiltinReply, holder: Option<&LeaseHolder>| {
        step(reply.row, &reply.run_id, RunStep::Lease, "in_flight");
        reply.outcome = RunStatus::Skipped;
        reply.skipped = Some("in_flight");
        reply.holder = holder.map(HolderView::from);
        reply.hook.status = HookStep::Skipped;
        Ok(Err(Box::new(reply)))
    };
    // The holder is inside `bd` with the cache mutex. Read the committed row
    // without waiting out the budget, so this tick reports that holder.
    if shared.try_lock().is_err()
        && let Some(holder) = &committed
    {
        return skip(reply, Some(holder));
    }
    // A step sc-cron timed out may still hold the cache: wait at most the
    // run's budget for it, then skip as in flight. The committed row is read
    // on the async side after this returns `NEED_LEASE`.
    let Some(mut guard) = hold_within(shared, payload.budget.work())? else {
        reply.outcome = RunStatus::Skipped;
        reply.skipped = Some(NEED_LEASE);
        reply.hook.status = HookStep::Skipped;
        step(reply.row, &reply.run_id, RunStep::Lease, "in_flight");
        return Ok(Err(Box::new(reply)));
    };
    let cache = &mut *guard;
    let clock = cache.clock();
    let budget = Budget::new(&*clock, &payload.budget);
    let lease = match TickLease::take(
        shared,
        cache,
        run_id,
        budget.hook_deadline(),
        ctx.holder_pid,
        Arc::clone(&ctx.client_gone),
    )? {
        LeaseTaken::Held(holder) => return skip(reply, Some(&holder)),
        LeaseTaken::Taken(lease) => lease,
    };
    reply.took_over = lease.took_over().map(HolderView::from);
    step(
        ctx.row,
        lease.run_id(),
        RunStep::Lease,
        if reply.took_over.is_some() {
            "took_over"
        } else {
            "taken"
        },
    );
    match steps(cache, &lease, payload, ctx, &budget, &mut reply) {
        Ok(request) => Ok(Ok(Prepared {
            lease,
            reply,
            clock,
            budget,
            request,
        })),
        Err(e) => {
            lease.release(cache);
            Err(e)
        }
    }
}

/// The drain, under `lease` (REQ-BDC-0722).
fn drain_step<S: CacheStore, L: DrainLock, B: CacheBackend>(
    cache: &mut Cache<S, L, B>,
    lease: &TickLease,
    row: SyncRow,
    sync: Deadline,
    reply: &mut BuiltinReply,
) -> DrainSummary {
    let clock = cache.clock();
    let mut drain = DrainSummary::default();
    let margin = HARD_MARGIN.min(sync.remaining(&*clock) / 2);
    let gate = Deadline::at(sync.instant().checked_sub(margin).unwrap_or(sync.instant()));
    match cache.drain(&DrainBudget {
        start_gate: gate,
        hard: sync,
    }) {
        Ok(report) => {
            drain.applied = report.applied.len();
            drain.escalated = report.escalated.len();
            step(
                row,
                lease.run_id(),
                RunStep::Drain,
                if report.busy { "busy" } else { "ok" },
            );
            reply.drain = Some(report);
        }
        Err(e) => {
            step(row, lease.run_id(), RunStep::Drain, e.code());
            drain.error = Some(ScopeError::of(&e));
        }
    }
    drain
}

/// Drain, scopes and the hook's request; `Ok(None)` when no hook is called.
fn steps<S: CacheStore, L: DrainLock, B: CacheBackend>(
    cache: &mut Cache<S, L, B>,
    lease: &TickLease,
    payload: &BuiltinPayload,
    ctx: &RunContext,
    budget: &Budget,
    reply: &mut BuiltinReply,
) -> Result<Option<HookRequest>, CacheError> {
    let clock = cache.clock();
    let sync = budget.sync_deadline();
    let drain = if ctx.stop.is_stopped() {
        reply.outcome = RunStatus::Stopped;
        DrainSummary::default()
    } else {
        drain_step(cache, lease, ctx.row, sync, reply)
    };
    for scope in cache.scopes()? {
        let result = if ctx.stop.is_stopped() {
            reply.outcome = RunStatus::Stopped;
            skipped(&scope)
        } else if sync.expired(&*clock) {
            skipped(&scope)
        } else {
            sync_one(cache, lease, &scope, sync)?
        };
        step_scope(ctx.row, lease.run_id(), &result);
        reply.scopes.push(result);
    }
    let Some(hook) = &payload.hook else {
        return Ok(None);
    };
    if ctx.stop.is_stopped() {
        reply.hook.status = HookStep::Skipped;
        reply.outcome = RunStatus::Stopped;
        return Ok(None);
    }
    let now = clock.now_utc();
    let state = cache.hook_state()?;
    if let Some(next) = state
        .next_attempt_at
        .as_ref()
        .filter(|n| n.unix() > now.unix())
    {
        step(ctx.row, lease.run_id(), RunStep::Hook, "backed_off");
        reply.hook.status = HookStep::BackedOff;
        reply.hook.next_attempt_at = Some(next.clone());
        return Ok(None);
    }
    // At most the offered count, and counts: never the whole backlog.
    let page = cache.unannounced_escalations_first(MAX_ESCALATIONS_OFFERED)?;
    let pending = cache.pending_summary()?;
    let left = budget.hook_deadline().remaining(&*clock);
    let deadline = Timestamp::from_unix(
        now.unix()
            .saturating_add(i64::try_from(left.as_secs()).unwrap_or(i64::MAX)),
    )
    .unwrap_or_else(|_| now.clone());
    let request = build_request(
        &RequestParts {
            run_id: lease.run_id(),
            now: &now,
            deadline: &deadline,
            cache_path: &ctx.cache_path,
            repo_root: &ctx.repo_root,
            drain: &drain,
            scopes: &reply.scopes,
            pending: &pending,
        },
        &page,
        MAX_HOOK_REQUEST_BYTES,
    );
    reply.hook.status = HookStep::Ok;
    reply.hook.module = Some(hook.target());
    reply.hook.offered = request.offered.len();
    reply.hook.escalated_remaining = request.remaining;
    Ok(Some(HookRequest {
        body: request.body,
        escalations: request.offered,
    }))
}

/// One scope's sync and its result, under `lease` (REQ-BDC-0727, 0729).
fn sync_one<S: CacheStore, L: DrainLock, B: CacheBackend>(
    cache: &mut Cache<S, L, B>,
    lease: &TickLease,
    scope: &Scope,
    deadline: Deadline,
) -> Result<ScopeResult, CacheError> {
    let (result, error, stored) = match cache.sync(&scope.id, deadline) {
        Ok(report) if report.deferred => (ScopeOutcome::Skipped, None, 0),
        Ok(report) => match &report.outage {
            Some(outage) => (
                ScopeOutcome::Outage,
                Some(ScopeError {
                    code: SyncCause::BdUnavailable.as_str(),
                    message: outage.last_error.clone(),
                    outage: true,
                }),
                report.stored,
            ),
            None => (ScopeOutcome::Ok, None, report.stored),
        },
        Err(e @ CacheError::SyncFailed { .. }) => {
            (ScopeOutcome::Failed, Some(ScopeError::of(&e)), 0)
        }
        Err(e) => {
            tracing::warn!(run_id = %lease.run_id(), scope = %scope.id, code = e.code(),
                "a scope's sync failed with a store error; the run stops");
            return Err(e);
        }
    };
    let state = cache.sync_state(&scope.id)?;
    Ok(ScopeResult {
        scope: scope.id.clone(),
        result,
        error,
        notified: state.notified(),
        failing_since: state.failing_since,
        stored,
    })
}

fn skipped(scope: &Scope) -> ScopeResult {
    ScopeResult {
        scope: scope.id.clone(),
        result: ScopeOutcome::Skipped,
        error: None,
        failing_since: None,
        notified: false,
        stored: 0,
    }
}

/// Records the hook's outcome, releases the lease and finishes the reply.
fn finish<S: CacheStore, L: DrainLock, B: CacheBackend>(
    shared: &Mutex<Cache<S, L, B>>,
    prepared: Prepared,
    outcome: Option<Result<HookSuccess, CacheError>>,
    period: Option<Duration>,
    row: SyncRow,
) -> Result<BuiltinReply, CacheError> {
    let Prepared {
        lease, mut reply, ..
    } = prepared;
    let mut guard = hold(shared)?;
    let cache = &mut *guard;
    let recorded = record_hook(cache, &lease, &mut reply, outcome, period, row);
    let released = lease.release(cache);
    step(
        row,
        &reply.run_id,
        RunStep::Reply,
        if released {
            "lease_released"
        } else {
            "lease_left_to_expiry"
        },
    );
    recorded.map(|()| reply)
}

fn record_hook<S: CacheStore, L: DrainLock, B: CacheBackend>(
    cache: &mut Cache<S, L, B>,
    lease: &TickLease,
    reply: &mut BuiltinReply,
    outcome: Option<Result<HookSuccess, CacheError>>,
    period: Option<Duration>,
    row: SyncRow,
) -> Result<(), CacheError> {
    match outcome {
        None => Ok(()),
        Some(Ok(success)) => {
            step(row, lease.run_id(), RunStep::Hook, "ok");
            reply.hook.status = HookStep::Ok;
            reply.hook.result = success.result;
            reply.hook.stderr = Some(success.stderr);
            cache.hook_succeeded()
        }
        Some(Err(e)) => {
            step(row, lease.run_id(), RunStep::Hook, "failed");
            let now = cache.clock().now_utc();
            let failures = cache.hook_state()?.consecutive_failures.saturating_add(1);
            let next = next_attempt(failures, period, &now);
            // Every child-derived text in `e` is already redacted and cut.
            let state = cache.hook_failed(&e.to_string(), next.as_ref())?;
            reply.hook.status = HookStep::Failed;
            if let CacheError::TickRunFailed { stderr, .. } = &e {
                reply.hook.stderr = Some(stderr.clone());
            }
            reply.hook.error = Some(error_object(&e));
            reply.hook.next_attempt_at = state.next_attempt_at;
            Ok(())
        }
    }
}

/// One step of a sync run.
enum RunStep {
    Lease,
    Drain,
    Hook,
    Reply,
}

impl RunStep {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Lease => "lease",
            Self::Drain => "drain",
            Self::Hook => "hook",
            Self::Reply => "reply",
        }
    }
}

/// One structured event per run step (REQ-BDC-0730).
fn step(row: SyncRow, run_id: &RunId, step: RunStep, outcome: &'static str) {
    tracing::info!(row = row.as_str(), run_id = %run_id, step = step.as_str(), outcome, "sync run step");
}

fn step_scope(row: SyncRow, run_id: &RunId, r: &ScopeResult) {
    let outcome = match r.result {
        ScopeOutcome::Ok => "ok",
        ScopeOutcome::Failed => "failed",
        ScopeOutcome::Outage => "outage",
        ScopeOutcome::Skipped => "skipped",
    };
    tracing::info!(row = row.as_str(), run_id = %run_id, step = "scope", scope = %r.scope, outcome, "sync run step");
}
