//! The Python-hook suite's opener: a `Cron<SharedDb>` whose built-in invoker
//! runs the post-sync hook against the fake cache.
//!
//! Tests write the built-in row and trigger it through `cron_run_once`. They
//! do not call `run_builtin` themselves, and they do not open `SqliteStore`
//! or `ScheduleStore`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bd_cache_model::{CacheError, CacheStore, DrainLock, Scope, SyncRow};
use bd_cache_sync::control::StopFlag;
use bd_cache_sync::payload::{SyncPayload, job_kind};
use bd_cache_sync::run::{BuiltinReply, RunContext, SharedCache, run_builtin};
use bd_cache_sync::{BuiltinPayload, ScheduleSet};
use sc_beads::CacheBackend;
use sc_cron::{Cron, CronApp, Schedule};
use sc_invoke::{Env, InvokeError, Invoker, Job, JobKind, Output};
use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use sc_storage::StorageError;
use tokio_util::sync::CancellationToken;

use super::World;

const SCHEDULES_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sc_cron_schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, body TEXT NOT NULL);";

type RunFut = Pin<Box<dyn Future<Output = Result<BuiltinReply, CacheError>> + Send>>;
type RunFn = Arc<dyn Fn(BuiltinPayload, RunContext) -> RunFut + Send + Sync>;

struct Quiet;

impl SqliteObservability for Quiet {
    fn emit(&self, _event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        Ok(())
    }
}

struct App;

impl CronApp for App {
    fn env(&self, _schedule: &Schedule) -> Result<Env, InvokeError> {
        Ok(Env::new())
    }
}

#[derive(Clone)]
struct Flags {
    stop: StopFlag,
    kill: StopFlag,
    expire: StopFlag,
}

impl Flags {
    fn fresh() -> Self {
        Self {
            stop: StopFlag::new(),
            kill: StopFlag::new(),
            expire: StopFlag::new(),
        }
    }
}

struct Drive {
    world: World,
    cache_path: PathBuf,
    replies: Mutex<Vec<BuiltinReply>>,
    period: Mutex<Option<Duration>>,
    flags: Mutex<Flags>,
    run: Mutex<RunFn>,
}

impl Drive {
    fn context(&self) -> RunContext {
        let flags = self.flags.lock().unwrap().clone();
        RunContext {
            row: SyncRow::Builtin,
            period: *self.period.lock().unwrap(),
            cache_path: self.cache_path.clone(),
            beads_dir: Some(self.world.dir.path().to_path_buf()),
            repo_root: self.world.dir.path().to_path_buf(),
            kill: flags.kill,
            stop: flags.stop,
            expire: flags.expire,
            holder_pid: std::process::id(),
            client_gone: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }
}

struct BuiltinHook {
    drive: Arc<Drive>,
}

fn invoke_failed(error: impl std::fmt::Display) -> InvokeError {
    InvokeError {
        kind: sc_invoke::ErrorKind::SpawnFailed,
        message: error.to_string(),
    }
}

#[async_trait::async_trait]
impl Invoker for BuiltinHook {
    fn kind(&self) -> JobKind {
        job_kind(SyncRow::Builtin)
    }

    fn validate(&self, spec: &serde_json::Value) -> Result<(), InvokeError> {
        SyncPayload::decode(spec)
            .map(|_| ())
            .map_err(|error| InvokeError {
                kind: sc_invoke::ErrorKind::InvalidSpec,
                message: error.to_string(),
            })
    }

    async fn invoke(
        &self,
        job: &Job,
        _input: &serde_json::Value,
        _env: &Env,
        cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        if cancel.is_cancelled() {
            return Err(InvokeError {
                kind: sc_invoke::ErrorKind::Cancelled,
                message: "the built-in sync row was cancelled".into(),
            });
        }
        let SyncPayload::Builtin(payload) =
            SyncPayload::decode(&job.spec).map_err(invoke_failed)?
        else {
            return Err(invoke_failed(
                "cache-builtin was given a python payload; the row was not run",
            ));
        };
        let ctx = self.drive.context();
        let run = Arc::clone(&self.drive.run.lock().unwrap());
        let reply = run(payload, ctx).await.map_err(invoke_failed)?;
        self.drive.replies.lock().unwrap().push(reply);
        Ok(vec![serde_json::json!({"outcome": "ok"})])
    }
}

fn runner_for<S, L, B>(cache: SharedCache<S, L, B>) -> RunFn
where
    S: CacheStore + 'static,
    L: DrainLock + 'static,
    B: CacheBackend + 'static,
{
    Arc::new(move |payload, ctx| {
        let cache = Arc::clone(&cache);
        Box::pin(async move {
            let run_id = bd_cache_sync::new_run_id(1_761_213_600_000);
            run_builtin(&cache, &payload, &ctx, run_id).await
        })
    })
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap()
}

/// A fake cache whose built-in row is triggered on `Cron<SharedDb>`.
pub struct HookCron {
    drive: Arc<Drive>,
    db: SharedDb,
    cron: Cron<SharedDb>,
}

impl HookCron {
    /// An empty world and the scheduler that triggers its built-in hook.
    pub async fn open() -> Self {
        let world = World::new();
        let cache_path = world.cache_file();
        let cache = world.shared(vec![]);
        let drive = Arc::new(Drive {
            world,
            cache_path,
            replies: Mutex::new(Vec::new()),
            period: Mutex::new(None),
            flags: Mutex::new(Flags::fresh()),
            run: Mutex::new(runner_for(cache)),
        });
        let db_path = drive.world.dir.path().join("schedules.sqlite3");
        let db = SharedDb::new(&db_path, Arc::new(Quiet), SharedReadPoolConfig::default()).unwrap();
        db.apply_schema(SCHEDULES_SCHEMA).unwrap();
        let mut invokers = sc_invoke::Invokers::new();
        invokers
            .register(Box::new(BuiltinHook {
                drive: Arc::clone(&drive),
            }))
            .unwrap();
        let cron = Cron::new(db.clone(), Arc::new(invokers), Arc::new(App));
        Self { drive, db, cron }
    }

    /// The fake world the hook reads.
    pub fn world(&self) -> &World {
        &self.drive.world
    }

    /// The cache file the trust check and `BD_CACHE_PATH` use.
    pub fn cache_path(&self) -> &std::path::Path {
        &self.drive.cache_path
    }

    /// Replaces the scopes the next run syncs.
    pub fn set_scopes(&self, scopes: Vec<Scope>) {
        let cache = self.drive.world.shared(scopes);
        self.set_runner(cache);
    }

    /// Runs the built-in hook against `cache` instead of the world's cache.
    pub fn set_runner<S, L, B>(&self, cache: SharedCache<S, L, B>)
    where
        S: CacheStore + 'static,
        L: DrainLock + 'static,
        B: CacheBackend + 'static,
    {
        *self.drive.run.lock().unwrap() = runner_for(cache);
    }

    /// The built-in row's period, kept across runs until replaced.
    pub fn set_period(&self, period: Option<Duration>) {
        *self.drive.period.lock().unwrap() = period;
    }

    /// Fresh stop flags for a run that the test holds open.
    pub fn arm(&self) {
        *self.drive.flags.lock().unwrap() = Flags::fresh();
    }

    /// The armed run's expire flag.
    pub fn expire(&self) -> StopFlag {
        self.drive.flags.lock().unwrap().expire.clone()
    }

    /// The armed run's kill flag.
    pub fn kill(&self) -> StopFlag {
        self.drive.flags.lock().unwrap().kill.clone()
    }

    /// The armed run's stop flag.
    pub fn stop(&self) -> StopFlag {
        self.drive.flags.lock().unwrap().stop.clone()
    }

    /// Writes `payload` and triggers the built-in row on a fresh set of flags.
    pub async fn run(&self, payload: &BuiltinPayload) -> BuiltinReply {
        self.arm();
        self.fire(payload).await
    }

    /// Writes `payload` and triggers the built-in row on the armed flags.
    pub async fn run_held(&self, payload: &BuiltinPayload) -> BuiltinReply {
        self.fire(payload).await
    }

    async fn fire(&self, payload: &BuiltinPayload) -> BuiltinReply {
        self.install(payload).await;
        let before = self.drive.replies.lock().unwrap().len();
        bd_cache_sync::cron_run_once(&self.cron).await.unwrap();
        let replies = self.drive.replies.lock().unwrap();
        assert!(replies.len() > before, "Cron did not run the built-in row");
        replies.last().unwrap().clone()
    }

    async fn install(&self, payload: &BuiltinPayload) {
        let hook = payload.hook.as_ref();
        let set = ScheduleSet {
            expr: "0 * * * * *".to_owned(),
            budget_ms: Some(millis(payload.budget.budget())),
            hook_reserve_ms: Some(millis(payload.budget.hook_reserve())),
            post_sync: hook.map(|hook| hook.target()),
            python: hook.map(|hook| hook.interpreter().path().to_path_buf()),
            env: hook
                .map(|hook| hook.env().names().to_vec())
                .unwrap_or_default(),
        };
        bd_cache_sync::schedules::set(&self.db, &set).await.unwrap();
    }
}
