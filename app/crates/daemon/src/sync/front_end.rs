//! Front-end verbs over the daemon's one `SharedDb`.
//!
//! [`execute`] is the call a front end makes for `cache schedule *`,
//! `cache cron run`, and `cache sync *`. The row changes go through
//! [`super::schedules`] on that handle.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bd_cache_api::Request;
use bd_cache_model::CacheError;
use sc_cron::Cron;
use sc_runtime_db_sqlite::SharedDb;

use super::cron::{cron_run_hurried, cron_run_once};
use super::schedules::{self, ScheduleSet, UsePython};

/// Runs one front-end request on `db`.
///
/// # Errors
///
/// The schedule verb's error. A request this module does not run is
/// `BD_CACHE.SCHEDULE_INVALID`.
pub async fn execute(
    db: &SharedDb,
    cron: &Cron<SharedDb>,
    cache_path: &Path,
    request: &Request,
) -> Result<(), CacheError> {
    match request {
        Request::ScheduleSet(set) => {
            schedules::set(
                db,
                &ScheduleSet {
                    expr: set.cron().to_owned(),
                    budget_ms: set.budget_ms(),
                    hook_reserve_ms: set.hook_reserve_ms(),
                    post_sync: set.post_sync().map(str::to_owned),
                    python: set.python().map(PathBuf::from),
                    env: set.env().to_vec(),
                },
            )
            .await
        }
        Request::ScheduleShow(_) => {
            schedules::show(cron).await?;
            Ok(())
        }
        Request::ScheduleEnable(_) => schedules::set_enabled(db, true).await,
        Request::ScheduleDisable(_) => schedules::set_enabled(db, false).await,
        Request::ScheduleClear(_) => {
            schedules::clear(db).await?;
            Ok(())
        }
        Request::CronRun(run) => {
            if run.once() {
                cron_run_once(cron).await
            } else {
                cron_run_hurried(cron, Duration::from_millis(run.shutdown_timeout_ms())).await
            }
        }
        Request::SyncUsePython(set) => {
            schedules::use_python(
                db,
                cache_path,
                &UsePython {
                    interpreter: PathBuf::from(set.python()),
                    module: set.module().to_owned(),
                    timeout: set.timeout_ms().map(Duration::from_millis),
                    env: set.env().to_vec(),
                    cron: set.cron().map(str::to_owned),
                },
            )
            .await
        }
        Request::SyncUseBuiltin(_) => schedules::use_builtin(db).await,
        Request::CacheTick(_) => cron_run_once(cron).await,
        _ => Err(bd_cache_model::CacheError::ScheduleInvalid {
            detail: "this request is not a schedule or sync verb".into(),
            field: "request",
            reason: bd_cache_model::ScheduleReason::OutOfRange,
        }),
    }
}
