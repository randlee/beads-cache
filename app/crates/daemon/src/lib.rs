//! HTTP adapters for the generated application.
//!
//! `/health` is mounted by sc-runtime and reports process liveness. It does
//! not check the application database. `GET /ready` probes the configured store.

pub mod agent_error;
pub mod beads_files;
pub mod composition;
#[cfg(feature = "cron")]
pub mod cron;
#[cfg(feature = "cron")]
pub mod migrate;
pub mod observability;
pub mod routes;
#[cfg(feature = "cron")]
pub mod sync;
#[cfg(feature = "cron")]
pub mod sync_job;

use std::path::PathBuf;

use sc_runtime::DaemonConfig;
use sc_transport::{AppName, TransportError};
use serde::Deserialize;

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "bd-cache";

/// Resolves the instance root from configuration or the transport default.
///
/// This does not invent an endpoint or a TCP port.
///
/// # Errors
///
/// Returns the transport error when the instance root cannot be resolved.
pub fn instance_root(config: &AppConfig, app: &AppName) -> Result<PathBuf, TransportError> {
    if let Some(root) = &config.daemon.transport.instance_root {
        return Ok(root.clone());
    }
    sc_transport::instance_root(app)
}

/// Maps a service store-open error into [`sc_runtime::RuntimeErrorKind::StoresFailed`].
///
/// `service` does not depend on `sc-runtime`. The daemon stores closure is the
/// one place that performs this mapping.
#[must_use]
pub fn map_store_open(err: service::StoreOpenError) -> sc_runtime::RuntimeError {
    sc_runtime::RuntimeError::stores_failed(err.code, err.cause, err.recovery, Some(err.detail))
}

/// Loads the beads files and opens that workspace's cache on one `SharedDb`.
///
/// # Errors
///
/// Returns the beads-file or store-open message.
#[cfg(feature = "cron")]
pub async fn open_workspace(repo: PathBuf) -> Result<(), String> {
    let loaded = beads_files::load(&repo).map_err(|error| error.to_string())?;
    store_sqlite::prime_identity(&loaded.cache_path, loaded.identity);
    open_application_database(loaded.cache_path).await
}

/// Opens one SQLite file and creates the cache schema on that handle.
///
/// The daemon startup path opens [`service::Stores`] and then applies the
/// scaffold cron schema to that same database. No second database file is
/// created.
///
/// # Errors
///
/// Returns the store-open or cron-startup message.
#[cfg(feature = "cron")]
pub async fn open_application_database(path: PathBuf) -> Result<(), String> {
    let stores = service::Stores::open(path)
        .await
        .map_err(|error| error.to_string())?;
    let logger = std::sync::Arc::new(
        sc_command::observability::NoopCanonicalLog::named_or_default(APP_NAME),
    );
    cron::open(&serde_json::Value::Null, stores.sqlite_database(), logger)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// `schedule set` on the daemon's `Cron<SharedDb>`.
///
/// # Errors
///
/// The store-open error, or `BD_CACHE.SCHEDULE_INVALID` for a rejected expression.
#[cfg(feature = "cron")]
pub async fn set_schedule(path: PathBuf, expr: &str) -> Result<(), String> {
    let cron = opened_cron(path).await?;
    sync::schedules::set(&cron.cron, expr)
        .await
        .map_err(|error| error.to_string())
}

/// `schedule enable` (`true`) or `schedule disable` (`false`).
///
/// # Errors
///
/// The store-open error, or `BD_CACHE.SCHEDULE_INVALID`.
#[cfg(feature = "cron")]
pub async fn set_schedule_enabled(path: PathBuf, enabled: bool) -> Result<(), String> {
    let cron = opened_cron(path).await?;
    sync::schedules::set_enabled(&cron.cron, enabled)
        .await
        .map_err(|error| error.to_string())
}

/// `schedule clear`.
///
/// # Errors
///
/// The store-open error.
#[cfg(feature = "cron")]
pub async fn clear_schedule(path: PathBuf) -> Result<bool, String> {
    let cron = opened_cron(path).await?;
    sync::schedules::clear(&cron.cron)
        .await
        .map_err(|error| error.to_string())
}

/// `schedule show` as name, expression, enabled.
///
/// # Errors
///
/// The store-open error.
#[cfg(feature = "cron")]
pub async fn show_schedule(path: PathBuf) -> Result<Vec<(String, String, bool)>, String> {
    let cron = opened_cron(path).await?;
    sync::schedules::show(&cron.cron)
        .await
        .map_err(|error| error.to_string())
}

/// `sync use-python` with an explicit expression.
///
/// # Errors
///
/// The store-open error, or `BD_CACHE.SCHEDULE_INVALID` for a rejected expression.
#[cfg(feature = "cron")]
pub async fn use_python(path: PathBuf, expr: &str) -> Result<(), String> {
    let cron = opened_cron(path).await?;
    sync::schedules::use_python(&cron.cron, expr)
        .await
        .map_err(|error| error.to_string())
}

/// `sync use-builtin` with an explicit expression.
///
/// # Errors
///
/// The store-open error, or `BD_CACHE.SCHEDULE_INVALID`.
#[cfg(feature = "cron")]
pub async fn use_builtin(path: PathBuf, expr: &str) -> Result<(), String> {
    let cron = opened_cron(path).await?;
    sync::schedules::use_builtin(&cron.cron, expr)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(feature = "cron")]
async fn opened_cron(path: PathBuf) -> Result<cron::OpenedCron, String> {
    let stores = service::Stores::open(path)
        .await
        .map_err(|error| error.to_string())?;
    let logger = std::sync::Arc::new(
        sc_command::observability::NoopCanonicalLog::named_or_default(APP_NAME),
    );
    cron::open(&serde_json::Value::Null, stores.sqlite_database(), logger)
        .map_err(|error| error.to_string())
}

include!("open/sqlite/sqlite.rs");
