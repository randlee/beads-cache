# sc-cron Architecture

Status: ADR-CRON-0001..0006 are Approved (lead ruling 2026-10-24, a-3 QA-1).
ADR-CRON-0007 and 0008 are Approved (Rand's rulings, 2026-10-25), which also amends
ADR-CRON-0006 (its amendment below). Domain code: `CRON`. Requirements:
[requirements.md](requirements.md). Governing repo-level decision:
[ADR-BDC-0006](../architecture.md#adr-bdc-0006-prototype-a-sqlite-backed-cron-crate-here-for-sc-runtime).
Created by sprint a-3, which lists ADR-CRON-0001..0006 in its `adrs`; extended
by sprint b-6 (ADR-CRON-0007, ADR-CRON-0008).

## Purpose

`sc-cron` is a generic SQLite-backed cron scheduler, extracted from an earlier
in-house scheduler. It carries over that scheduler's scheduling behaviour and
leaves out everything specific to its host: hooks, teams, phases, its sealed
scheduler boundary and its error type. It depends on no workspace crate, so it
can move to sc-runtime unchanged (REQ-CRON-0011). Its callers' designs are in their own
docs (*Amended by ADR-CRON-0009 (phase-B planning PR, sc-cron generality review)*).

## Module layout

| Module | Contents |
|---|---|
| `clock` | `Clock`, `SystemClock`; `ManualClock` (feature `test-utils`); monotonic sleep helper |
| `jitter` | `JitterSource`, `SystemJitter`; `SeqJitter` (feature `test-utils`); the jitter bound |
| `expr` | `CronExpr`: parse (five-field crontab, six/seven fields, `@` macros), future-occurrence check, `next_run` |
| `types` | `ScheduleId`, `Generation`, `ScheduleName`, `RunTimeout`, `ScheduleSpec`, `NewSchedule`, `Schedule` (with `enabled`), `RunOutcome`, `StopDecision` |
| `timestamp` | `Timestamp`, the validated instant on the store port |
| `limits` | `MAX_NAME_LEN`, `MAX_EXPR_LEN`, `MAX_PAYLOAD_BYTES`, `MAX_TIMEOUT`; the payload check |
| `error` | `CronError`, `StoreError`, `StoreErrorKind` |
| `store` | the `ScheduleStore` port |
| `sqlite` | `SqliteScheduleStore`, `SCHEMA_VERSION` |
| `job` | the `Job` trait |
| `hook` | `HookTarget`, `PythonHook`, `HookEvent`, `HookCall`, `HookOutput`, `HookStatus`, `kill_budget`: the Python hook runner and its protocol |
| `process` | the supervised child (crate-private): process group or job object, capped output |
| `scheduler` | `Scheduler`, `MissedTickPolicy`, `WorkerHandle` |
| `worker` | the worker task (crate-private) |

Third-party dependencies: `async-trait`, `chrono`, `cron` 0.17, `getrandom`,
`process-wrap` (hook process group and job object, ADR-CRON-0008),
`rusqlite` (bundled), `serde_json`, `tempfile` (a hook's working directory),
`tokio` (with `process` and `io-util`), `tracing`. The `sc-cron` row of
[docs/architecture.md](../architecture.md) lists the same set.

## Public contract

This is the implemented contract, and it supersedes the sketch the sprint
doc first carried (ADR-CRON-0006). The sprint doc's Public contract section
points here. The doc comments in the crate are the full reference.

```rust
// Time and randomness
#[async_trait]
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
    fn monotonic_now(&self) -> Instant { Instant::now() }
    async fn sleep_until(&self, target: DateTime<Utc>);
}
pub struct SystemClock;
pub struct ManualClock;   // test-utils: new, advance, set, jump_wall, parks,
                          // wait_parks_above, wait_parked_at, advance_settled
pub trait JitterSource: Send + Sync { fn jitter(&self, max: Duration) -> Duration; }
pub struct SystemJitter;
pub struct SeqJitter;     // test-utils: new, push, calls

// Validated values
pub struct Timestamp;     // from_datetime, as_datetime, FromStr, Display (fixed-width RFC 3339)
pub struct ScheduleName;  // new / FromStr, as_str
pub struct CronExpr;      // parse / FromStr, as_str; 5 fields (crontab), 6-7 fields, @macros
pub struct RunTimeout;    // new(Duration), get
pub const MAX_NAME_LEN: usize = 128;
pub const MAX_EXPR_LEN: usize = 256;
pub const MAX_PAYLOAD_BYTES: usize = 65536;
pub const MAX_TIMEOUT: Duration = 24 h;

pub struct ScheduleId(u64);                         // new, get
pub struct Generation(NonZeroU32);                  // FIRST, new, get, next
pub struct ScheduleSpec { pub name: ScheduleName, pub expr: CronExpr, pub timeout: RunTimeout,
    pub payload: serde_json::Value }                // ScheduleSpec::new(&str, &str, Duration, Value)
pub struct NewSchedule { pub spec: ScheduleSpec, pub jitter: Duration, pub next_run_at: Timestamp }
pub struct Schedule { pub id: ScheduleId, pub generation: Generation, pub spec: ScheduleSpec,
    pub jitter: Duration, pub created_at: Timestamp, pub next_run_at: Option<Timestamp>,
    pub last_run_at: Option<Timestamp>, pub last_outcome: Option<RunOutcome>,
    pub ended_at: Option<Timestamp>, pub stop_reason: Option<String>,
    pub enabled: bool }                             // is_active()
pub enum RunOutcome { Ok, Refused(String), Failed(String), TimedOut }
pub enum StopDecision { Continue, Disable(String), Delete(String),
    Stop(String) /* alias of Delete, ADR-CRON-0007 */ }

// Store port: stores read no clock
pub trait ScheduleStore: Send + Sync {
    fn create(&self, schedule: &NewSchedule, created_at: Timestamp) -> Result<Schedule, CronError>;
    fn get(&self, id: ScheduleId) -> Result<Option<Schedule>, CronError>;
    fn list_active(&self) -> Result<Vec<Schedule>, CronError>;
    fn record_run(&self, id: ScheduleId, generation: Generation, at: Timestamp, outcome: &RunOutcome) -> Result<bool, CronError>;
    fn set_next(&self, id: ScheduleId, generation: Generation, next_run_at: Timestamp) -> Result<bool, CronError>;
    fn stop(&self, id: ScheduleId, generation: Generation, at: Timestamp, reason: &str) -> Result<bool, CronError>;
    // set_next also returns false for a disabled schedule (REQ-CRON-0014)
    fn set_enabled(&self, name: &ScheduleName, enabled: bool) -> Result<bool, CronError>; // only that column
    fn disable(&self, id: ScheduleId, generation: Generation, at: Timestamp, reason: &str) -> Result<bool, CronError>;
}
pub struct SqliteScheduleStore;                     // open(path), open_in_memory()
pub const SCHEMA_VERSION: i64 = 2;                  // a version 1 file gains `enabled` on open

#[async_trait]
pub trait Job: Send + Sync {
    async fn run(&self, payload: &serde_json::Value, deadline: Instant) -> RunOutcome;
    async fn should_stop(&self, payload: &serde_json::Value) -> StopDecision;
}

// Hook targets (REQ-CRON-0013, ADR-CRON-0008)
pub enum HookTarget { Rust(Arc<dyn Job>), Python(PythonHook) }
pub struct PythonHook;    // new(interpreter, module) -> Result, interpreter(), module(),
                          // async invoke(&clock, &HookCall) -> Result<HookOutput, CronError>
pub enum HookEvent { Tick, Stop }                   // as_str: "cron.tick", "cron.stop"
pub struct HookCall<'a> { pub event: HookEvent, pub schedule: &'a ScheduleName,
    pub payload: &'a serde_json::Value, pub timeout: RunTimeout, pub deadline: Instant }
pub struct HookOutput { pub status: HookStatus, pub stdout: String, pub stderr: String,
    pub stdout_truncated: bool, pub stderr_truncated: bool }
pub enum HookStatus { Exited(ExitStatus), TimedOut }
pub fn kill_budget(timeout: Duration, deadline: Instant, now: Instant) -> Duration;
pub const HOOK_PROTOCOL: &str = "sc-cron.hook.v1";
pub const MAX_HOOK_OUTPUT_BYTES: usize = 65536;

pub enum MissedTickPolicy { Coalesce, Skip }        // default Coalesce
impl<S: ScheduleStore, C: Clock, J: JitterSource> Scheduler<S, C, J> {
    pub fn new(store: Arc<S>, clock: Arc<C>, jitter: Arc<J>) -> Self;
    pub fn with_missed_tick_policy(self, policy: MissedTickPolicy) -> Self;
    pub fn store(&self) -> &Arc<S>;
    pub fn start(&self, spec: ScheduleSpec) -> Result<Schedule, CronError>;
    pub async fn start_async(&self, spec: ScheduleSpec) -> Result<Schedule, CronError>;
    pub fn stop(&self, id: ScheduleId, generation: Generation, reason: &str) -> Result<(), CronError>;
    pub async fn stop_async(&self, id: ScheduleId, generation: Generation, reason: &str) -> Result<(), CronError>;
    pub fn set_enabled(&self, name: &ScheduleName, enabled: bool) -> Result<(), CronError>;
    pub async fn set_enabled_async(&self, name: &ScheduleName, enabled: bool) -> Result<(), CronError>;
    pub fn spawn_worker(&self, job: Arc<dyn Job>) -> WorkerHandle;       // HookTarget::Rust(job)
    pub fn spawn_worker_for(&self, target: HookTarget) -> WorkerHandle;
}
impl WorkerHandle {
    pub async fn shutdown(self, deadline: tokio::time::Instant) -> bool;
    pub fn is_finished(&self) -> bool;
}

// Errors
#[non_exhaustive]
pub enum CronError { BadExpression(String), InvalidSpec(String), AlreadyActive(ScheduleName),
    NotFound(ScheduleName), HookFailed(String),
    Store(StoreError), Fenced { id: ScheduleId, generation: Generation } }   // code(), recovery(), source()
pub struct StoreError;    // new(kind, context), with_source(e), kind(), context()
#[non_exhaustive]
pub enum StoreErrorKind { Busy, Corrupt, SchemaMismatch, Unavailable, Other }   // as_str(), recovery()
```

## Data model

One table, `sc_cron_schedule`, in a database file of its own
(`PRAGMA user_version` = `SCHEMA_VERSION`):

| Column | Meaning |
|---|---|
| `id` | stable id, kept when an ended name is restarted |
| `generation` | fencing generation, 1..=u32::MAX |
| `name` | unique, 1..=128 bytes (CHECK) |
| `expr`, `timeout_ms`, `jitter_ms`, `payload` (JSON text, <= 64 KiB) | the spec and its stored jitter |
| `created_at` | when (re)started |
| `next_run_at` | set exactly while active (CHECK) |
| `last_run_at`, `last_outcome` | last recorded run (`ok`, `refused: m`, `failed: m`, `timed_out`) |
| `ended_at`, `stop_reason` | null exactly while active (CHECK) |
| `enabled` | 1 or 0 (CHECK), default 1; a disabled active schedule never fires (REQ-CRON-0014) |

`SCHEMA_VERSION` is 2. A version 1 file has no `enabled` column; opening it
runs `ALTER TABLE ... ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1 CHECK
(enabled IN (0, 1))` and sets version 2 in the same immediate transaction, so
every existing schedule stays enabled.

Timestamps are written as RFC 3339 UTC text with a fixed six-digit fraction
(`Timestamp`'s `Display`), so they sort in time order. Run-state updates are
guarded by `id = ? AND generation = ? AND ended_at IS NULL`; `set_next` adds
`AND enabled = 1`, so a disabled row is refused its next run, which makes a
worker that has not reloaded notice before it launches. `set_enabled` is
guarded by `name = ? AND ended_at IS NULL` and sets only `enabled`; `disable`
(the stop check's answer) is fenced like a run-state write and also stores the
reason as the last outcome, `Refused(reason)`. A value that
does not decode is a `StoreErrorKind::Corrupt` error naming the row.

## Worker

`spawn_worker` starts one tokio task. It holds one slot per active schedule:
the row (with its parsed `CronExpr`), the next run, and at most one run in
flight with its monotonic deadline. Each pass, checking for shutdown
between slots:

1. Reload from `list_active` if signalled (by `start`, `stop`,
   `set_enabled` or a fenced write), a retry is due, or the reload poll
   is due. A disabled row gets no
   slot, so it never fires and a run in flight for it is cancelled. A slot
   whose `(id, generation)` is unchanged and still enabled is kept with its
   run in flight. Any other old slot is dropped, which cancels
   its run. If shutdown is requested mid-reload, no new slot is built but
   unchanged slots are still kept, so their runs reach the drain. A failed
   reload (including a corrupt row) is logged with its code and retried
   after 1 s, doubling to 60 s (the shift is capped, so it never
   overflows). A store error on a write that dropped a slot is never silent:
   - A stop check's `Delete` or `Disable` whose `stop` or `disable` write
     returns an error (not `false`): the slot is already dropped but the row is
     still active and enabled, and its stored next run was advanced when the run
     launched, so the worker schedules a reload and the slot comes back.
   - An exhausted schedule (no occurrence after the one that just ran) whose
     ending `stop` write returns an error: the row's stored next run is still
     the occurrence that has run, so a slot rebuilt from it would run that
     occurrence again, whether rebuilt by a retry or by the reload poll. The worker instead keeps the schedule on a pending-end
     list: `new_slot` builds no slot for a pending schedule, so it cannot run
     again, and the `stop` write itself is retried. A pending end is lost only
     if the process exits first, when the final occurrence runs once more on
     the next start.
   - Both retries use one backoff, 1 s doubling to 60 s, that a successful
     reload does not reset: only a stop or disable write that reaches the store
     does. A store that keeps failing that write is therefore retried at 1 s,
     2 s, 4 s ... 60 s, and the reload poll adds no stop attempts.
   The reload poll: every successful reload sets the next reload due one
   interval after the moment it began (`Scheduler::with_reload_poll`, default
   30 s, minimum 1 s, on the injected clock), so the worker reloads at least
   once per interval whatever the rows are, with no signal. A schedule
   started, restarted, enabled, disabled or stopped by another process sends
   no signal, and the worker holds no slot for a new, disabled or ended row,
   so this poll is the only way it notices a start, restart or enable (and
   the next tick's refused `set_next` is only a faster path for a disable or
   stop). The change is noticed at most one interval after it is stored, while
   the store can be read. The poll costs one `list_active` query per interval;
   unchanged slots are kept with their runs in flight.
2. Cancel every run whose deadline has passed on `Clock::monotonic_now`,
   and record `TimedOut`.
3. For each due slot: compute and store the next run (a fenced `set_next`
   skips the launch and reloads at once), then skip it if a run is in
   flight, skip it if missed under `Skip`, or launch it.
4. Sleep on `Clock::sleep_until` until the earliest next run, run
   deadline (converted from monotonic to wall time), reload retry or
   reload poll, unless a reload signal, a finished run or shutdown comes
   first.

A launched run is its own task: the stop check, then `run` with the
deadline, for a Rust target; for a Python target the `cron.stop` hook, then the
`cron.tick` hook, each started with the run's deadline and killed at
`kill_budget` (ADR-CRON-0008). The stop check's answer is acted on by the
worker: `Continue` runs, `Disable` stores the flag and reason (fenced) and drops
the slot, `Delete` ends the schedule (fenced) and drops the slot. A stop check
that panics, times out or, for Python, fails or answers malformed, skips the run
and records `Failed` or `TimedOut`; the slot stays. The worker records its
result. The worker is the only caller of
`sleep_until`, so `ManualClock`'s parks, each tagged with the time it saw,
tell a test that the worker has settled at a given time. Store calls run on
tokio's blocking pool.

## Architecture Decision Records

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
