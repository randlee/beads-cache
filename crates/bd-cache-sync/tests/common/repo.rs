//! A repository whose schedule table is `Cron<SharedDb>`.
//!
//! The in-process `compose*` openers are gone. Tests open one `SharedDb`,
//! apply the sc-cron 0.5 table, and talk to that `Cron`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bd_cache_model::CacheError;
use bd_cache_sync::payload::job_kind;
use bd_cache_sync::{BUILTIN_ROW, PYTHON_ROW, ScheduleSet, ScheduleView, UsePython};
use sc_cron::{Cron, CronApp, Schedule};
use sc_invoke::{Env, InvokeError, Invoker, Job, JobKind, Output};
use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use sc_storage::StorageError;
use tokio_util::sync::CancellationToken;

use super::TempDir;

const SCHEDULES_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sc_cron_schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, body TEXT NOT NULL);";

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

/// Records each job kind `Cron` triggers.
pub struct Seen {
    kind: JobKind,
    pub calls: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl Invoker for Seen {
    fn kind(&self) -> JobKind {
        self.kind.clone()
    }

    fn validate(&self, _spec: &serde_json::Value) -> Result<(), InvokeError> {
        Ok(())
    }

    async fn invoke(
        &self,
        job: &Job,
        _input: &serde_json::Value,
        _env: &Env,
        _cancel: CancellationToken,
    ) -> Result<Output, InvokeError> {
        self.calls
            .lock()
            .unwrap()
            .push(job.kind.as_str().to_owned());
        Ok(Vec::new())
    }
}

/// One cache file and the `Cron<SharedDb>` that owns its schedule table.
pub struct Repo {
    /// The repository root.
    pub dir: TempDir,
    /// The open database.
    pub db: SharedDb,
    /// The scheduler over that database.
    pub cron: Cron<SharedDb>,
    /// The cache file path stored in a Python payload.
    pub cache_path: PathBuf,
    /// Job kinds `cron_run_once` triggered.
    pub calls: Arc<Mutex<Vec<String>>>,
}

impl Repo {
    /// An empty repository and its schedule table.
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join(".beads").join("bd-cache.sqlite3");
        std::fs::create_dir_all(cache_path.parent().unwrap()).unwrap();
        let db = SharedDb::new(
            &cache_path,
            Arc::new(Quiet),
            SharedReadPoolConfig::default(),
        )
        .unwrap();
        db.apply_schema(SCHEDULES_SCHEMA).unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut invokers = sc_invoke::Invokers::new();
        for row in [
            bd_cache_model::SyncRow::Builtin,
            bd_cache_model::SyncRow::Python,
        ] {
            invokers
                .register(Box::new(Seen {
                    kind: job_kind(row),
                    calls: Arc::clone(&calls),
                }))
                .unwrap();
        }
        let cron = Cron::new(db.clone(), Arc::new(invokers), Arc::new(App));
        Self {
            dir,
            db,
            cron,
            cache_path,
            calls,
        }
    }

    pub async fn set(&self, set: &ScheduleSet) -> Result<(), CacheError> {
        bd_cache_sync::schedules::set(&self.db, set).await
    }

    pub async fn show(&self) -> Result<Vec<ScheduleView>, CacheError> {
        bd_cache_sync::schedules::show(&self.cron).await
    }

    pub async fn enable(&self, enabled: bool) -> Result<(), CacheError> {
        bd_cache_sync::schedules::set_enabled(&self.db, enabled).await
    }

    pub async fn clear(&self) -> Result<bool, CacheError> {
        bd_cache_sync::schedules::clear(&self.db).await
    }

    pub async fn use_python(&self, request: &UsePython) -> Result<(), CacheError> {
        bd_cache_sync::schedules::use_python(&self.db, &self.cache_path, request).await
    }

    pub async fn use_builtin(&self) -> Result<(), CacheError> {
        bd_cache_sync::schedules::use_builtin(&self.db).await
    }

    pub async fn run_once(&self) -> Result<(), CacheError> {
        bd_cache_sync::cron_run_once(&self.cron).await
    }

    /// `(builtin enabled, python enabled)`. `None` means the row is absent.
    pub async fn flags(&self) -> (Option<bool>, Option<bool>) {
        let rows = self.show().await.unwrap();
        (
            rows.iter()
                .find(|row| row.name == BUILTIN_ROW)
                .map(|row| row.enabled),
            rows.iter()
                .find(|row| row.name == PYTHON_ROW)
                .map(|row| row.enabled),
        )
    }
}

/// A stub interpreter for the Python row.
#[cfg(unix)]
pub struct PyStub {
    /// Its directory.
    pub dir: TempDir,
    /// The interpreter.
    pub python: PathBuf,
}

#[cfg(unix)]
impl PyStub {
    /// A stub whose script succeeds.
    #[must_use]
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let python = dir.path().join("python");
        let body = r#"#!/bin/sh
d="@DIR@"
if [ "$2" = -c ]; then [ -f "$d/noimport" ] && exit 1; exit 0; fi
input=$(cat)
case "$input" in *'"cron.stop"'*) ev=stop ;; *) ev=tick ;; esac
n=$(( $(cat "$d/$ev.count" 2>/dev/null || echo 0) + 1 )); echo $n > "$d/$ev.count"
printf '%s' "$input" > "$d/$ev.$n.json"
env > "$d/$ev.env"
printf '%s\n' "$@" > "$d/$ev.argv"
if [ "$ev" = stop ]; then
  if [ -f "$d/stopgate" ]; then
    : > "$d/stop.started"; i=0
    while [ ! -s "$d/stopgate" ] && [ $i -lt 600 ]; do sleep 0.05; i=$((i+1)); done
  fi
  [ -f "$d/vanish" ] && rm -f "$0"
  if [ -f "$d/stop" ]; then cat "$d/stop"; else echo '{"action": "continue"}'; fi
  exit 0
fi
mode=$(cat "$d/tick" 2>/dev/null)
case "$mode" in
  exit:*) echo "script failed: ${mode#exit:}" >&2; exit "${mode#exit:}" ;;
  sleep) exec sleep 3600 ;;
  stderr:*) printf '%s' "${mode#stderr:}" >&2; exit 0 ;;
  leak) i=0; while [ $i -lt 400 ]; do printf 'leak %s ' "$HOME" >&2; i=$((i+1)); done; exit 1 ;;
  grandchild) exec 3> "$d/life"; ( trap '' TERM; echo up > "$d/ready"; exec sleep 3600 ) & wait; exit 0 ;;
esac
exit 0
"#
        .replace("@DIR@", &dir.path().display().to_string());
        super::script(&python, &body);
        Self { dir, python }
    }

    /// Writes `name` in its directory.
    pub fn set(&self, name: &str, text: &str) {
        std::fs::write(self.dir.path().join(name), text).unwrap();
    }

    /// How many `event` calls it saw.
    #[must_use]
    pub fn count(&self, event: &str) -> usize {
        std::fs::read_to_string(self.dir.path().join(format!("{event}.count")))
            .map_or(0, |text| text.trim().parse().unwrap())
    }
}
