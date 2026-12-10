#![allow(
    missing_docs,
    missing_debug_implementations,
    redundant_imports,
    clippy::all,
    clippy::pedantic,
    clippy::map_err_ignore,
    clippy::cast_possible_truncation,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::clone_on_ref_ptr,
    rustdoc::private_intra_doc_links,
    rustdoc::broken_intra_doc_links,
    reason = "folded from the app scaffold daemon"
)]

//! HTTP adapters for the generated application.
//!
//! `/health` is mounted by sc-runtime and reports process liveness. It does
//! not check the application database. `GET /ready` probes the configured store.

pub mod agent_error;
mod api_types;
#[cfg(feature = "cron")]
pub mod bdc;
pub mod beads_files;
pub mod composition;
#[cfg(feature = "cron")]
pub mod cron;
#[cfg(feature = "cron")]
pub mod migrate;
pub mod observability;
pub mod routes;
pub mod service;
#[cfg(feature = "cron")]
pub mod sync_job;

use std::path::PathBuf;

use sc_runtime::DaemonConfig;
use sc_transport::{AppName, TransportError};
use serde::Deserialize;

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "bd-cache";

/// Whether this process may bind `text`.
///
/// A Unix release build accepts only `uds:`. Windows, and a Unix build with
/// debug assertions, accept `tcp:127.0.0.1:<port>` and reject every other TCP
/// address. Anything else is left for sc-runtime to report.
///
/// # Errors
///
/// A TCP address on a Unix release build, a TCP address that is not
/// `127.0.0.1`, or a Unix socket on Windows.
pub fn product_endpoint(text: &str) -> Result<(), String> {
    if let Some(rest) = text.strip_prefix("tcp:") {
        return tcp_product_endpoint(rest);
    }
    if text.starts_with("uds:") {
        return uds_product_endpoint();
    }
    Ok(())
}

fn tcp_product_endpoint(rest: &str) -> Result<(), String> {
    #[cfg(all(unix, not(debug_assertions)))]
    {
        let _ = rest;
        return Err("a Unix release build binds the Unix socket only".to_owned());
    }
    #[cfg(any(windows, debug_assertions))]
    {
        let addr: std::net::SocketAddr = rest
            .parse()
            .map_err(|error| format!("tcp endpoint {rest:?} is not a socket address: {error}"))?;
        if addr.ip() != std::net::Ipv4Addr::LOCALHOST {
            return Err("tcp listens on 127.0.0.1 only".to_owned());
        }
        Ok(())
    }
}

fn uds_product_endpoint() -> Result<(), String> {
    #[cfg(windows)]
    {
        Err("Windows binds tcp:127.0.0.1:0".to_owned())
    }
    #[cfg(unix)]
    {
        Ok(())
    }
}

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

/// A daemon failure that keeps [`bd_cache_model::CacheError`] and its code.
#[derive(Debug)]
pub enum DaemonError {
    /// The cache store refused the call.
    Cache(bd_cache_model::CacheError),
    /// Beads files could not be loaded. The loader error is [`Error::source`].
    Beads(beads_files::BeadsLoadError),
    /// The application database could not be opened. The open error is [`Error::source`].
    StoreOpen(service::StoreOpenError),
    /// The scheduler could not be opened. The open error is [`Error::source`].
    #[cfg(feature = "cron")]
    CronOpen(cron::CronOpenError),
}

impl std::fmt::Display for DaemonError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cache(error) => write!(formatter, "{error}"),
            Self::Beads(error) => write!(formatter, "{error}"),
            Self::StoreOpen(error) => write!(formatter, "{error}"),
            #[cfg(feature = "cron")]
            Self::CronOpen(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for DaemonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Cache(error) => Some(error),
            Self::Beads(error) => Some(error),
            Self::StoreOpen(error) => Some(error),
            #[cfg(feature = "cron")]
            Self::CronOpen(error) => Some(error),
        }
    }
}

impl From<bd_cache_model::CacheError> for DaemonError {
    fn from(error: bd_cache_model::CacheError) -> Self {
        Self::Cache(error)
    }
}

/// Loads the beads files and opens that workspace's cache on one `SharedDb`.
///
/// # Errors
///
/// Returns the beads-file or store-open failure.
#[cfg(feature = "cron")]
pub async fn open_workspace(repo: PathBuf) -> Result<(), DaemonError> {
    let loaded = beads_files::load(&repo).map_err(DaemonError::Beads)?;
    bd_cache_store::prime_identity(&loaded.cache_path, loaded.identity);
    open_application_database(loaded.cache_path).await
}

/// Opens one SQLite file and creates the cache schema on that handle.
///
/// # Errors
///
/// Returns the store-open or cron-startup failure.
#[cfg(feature = "cron")]
pub async fn open_application_database(path: PathBuf) -> Result<(), DaemonError> {
    let _handle = opened_handle(path).await?;
    Ok(())
}

/// `schedule set` on the daemon's one open database.
///
/// A file that still has `sc_cron_schedule` is updated in that table and is
/// not migrated.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a rejected expression, before any file is created.
#[cfg(feature = "cron")]
pub async fn set_schedule(path: PathBuf, expr: &str) -> Result<(), DaemonError> {
    let parsed = sc_cron::CronExpr::parse(expr).map_err(|_| {
        bd_cache_model::CacheError::ScheduleInvalid {
            detail: format!(
                "{expr} is rejected; the accepted form is six fields, seven fields, or @hourly, @daily, @weekly, @monthly, or @yearly"
            ),
            field: "cron",
            reason: bd_cache_model::ScheduleReason::OutOfRange,
        }
    })?;
    if migrate::legacy_schedule_present(&path)? {
        let claimed = bd_cache_store::SqliteStore::open_claimed(&path)?;
        migrate::repair_schedule_expr(
            &claimed.conn,
            &path,
            bd_cache_model::SyncRow::Builtin.as_str(),
            &parsed,
        )?;
        return Ok(());
    }
    let handle = opened_handle(path).await?;
    bd_cache_sync::schedules::set(
        &handle.stores.sqlite_database(),
        &bd_cache_sync::schedules::ScheduleSet {
            expr: expr.to_owned(),
            budget_ms: None,
            hook_reserve_ms: None,
            post_sync: None,
            python: None,
            env: Vec::new(),
        },
    )
    .await?;
    Ok(())
}

/// `schedule enable` (`true`) or `schedule disable` (`false`).
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when the built-in row is absent or both rows
/// would be enabled.
#[cfg(feature = "cron")]
pub async fn set_schedule_enabled(path: PathBuf, enabled: bool) -> Result<(), DaemonError> {
    let handle = opened_handle(path).await?;
    bd_cache_sync::schedules::set_enabled(&handle.stores.sqlite_database(), enabled).await?;
    Ok(())
}

/// `schedule clear`.
///
/// # Errors
///
/// The store-open failure.
#[cfg(feature = "cron")]
pub async fn clear_schedule(path: PathBuf) -> Result<bool, DaemonError> {
    let handle = opened_handle(path).await?;
    Ok(bd_cache_sync::schedules::clear(&handle.stores.sqlite_database()).await?)
}

/// `schedule show`.
///
/// # Errors
///
/// The store-open failure.
#[cfg(feature = "cron")]
pub async fn show_schedule(
    path: PathBuf,
) -> Result<Vec<bd_cache_sync::schedules::ScheduleView>, DaemonError> {
    let handle = opened_handle(path).await?;
    Ok(bd_cache_sync::schedules::show(&handle.cron.cron).await?)
}

/// `sync use-python`.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` for a rejected expression or interpreter.
#[cfg(feature = "cron")]
pub async fn use_python(
    path: PathBuf,
    interpreter: PathBuf,
    module: impl Into<String>,
    timeout: Option<std::time::Duration>,
    env: Vec<String>,
    cron: Option<String>,
) -> Result<(), DaemonError> {
    let handle = opened_handle(path.clone()).await?;
    bd_cache_sync::schedules::use_python(
        &handle.stores.sqlite_database(),
        &path,
        &bd_cache_sync::schedules::UsePython {
            interpreter,
            module: module.into(),
            timeout,
            env,
            cron,
        },
    )
    .await?;
    Ok(())
}

/// `sync use-builtin`. This only enables the built-in row.
///
/// # Errors
///
/// `BD_CACHE.SCHEDULE_INVALID` when the built-in row is absent.
#[cfg(feature = "cron")]
pub async fn use_builtin(path: PathBuf) -> Result<(), DaemonError> {
    let handle = opened_handle(path).await?;
    bd_cache_sync::schedules::use_builtin(&handle.stores.sqlite_database()).await?;
    Ok(())
}

#[cfg(feature = "cron")]
struct OpenedHandle {
    stores: service::Stores,
    cron: cron::OpenedCron,
}

#[cfg(feature = "cron")]
async fn opened_handle(path: PathBuf) -> Result<OpenedHandle, DaemonError> {
    let stores = service::Stores::open(path.clone())
        .await
        .map_err(DaemonError::StoreOpen)?;
    let logger = std::sync::Arc::new(
        sc_command::observability::NoopCanonicalLog::named_or_default(APP_NAME),
    );
    let cron = cron::open(
        &serde_json::Value::Null,
        stores.sqlite_database(),
        logger,
        path,
    )
    .map_err(DaemonError::CronOpen)?;
    Ok(OpenedHandle { stores, cron })
}

#[cfg(test)]
mod product_endpoint_tests {
    use super::product_endpoint;

    #[test]
    fn unix_release_rejects_tcp_and_keeps_the_unix_socket() {
        let uds = product_endpoint("uds:/tmp/bdc.sock");
        #[cfg(all(unix, not(debug_assertions)))]
        {
            assert!(uds.is_ok(), "{uds:?}");
            let tcp = product_endpoint("tcp:127.0.0.1:0")
                .err()
                .unwrap_or_default();
            assert!(
                tcp.contains("Unix socket only"),
                "a Unix release build must refuse tcp, got {tcp}"
            );
            let wide = product_endpoint("tcp:0.0.0.0:9").err().unwrap_or_default();
            assert!(!wide.is_empty(), "{wide}");
        }
        #[cfg(all(unix, debug_assertions))]
        {
            assert!(uds.is_ok(), "{uds:?}");
            assert!(product_endpoint("tcp:127.0.0.1:0").is_ok());
            assert!(product_endpoint("tcp:0.0.0.0:9").is_err());
        }
        #[cfg(windows)]
        {
            let _ = uds;
            assert!(product_endpoint("tcp:127.0.0.1:0").is_ok());
            assert!(product_endpoint("tcp:0.0.0.0:9").is_err());
            assert!(product_endpoint("uds:C:/bdc.sock").is_err());
        }
    }
}

include!("open/sqlite/sqlite.rs");
