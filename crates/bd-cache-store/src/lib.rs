#![allow(
    missing_docs,
    missing_debug_implementations,
    redundant_imports,
    clippy::all,
    clippy::pedantic,
    clippy::map_err_ignore,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    rustdoc::private_intra_doc_links,
    rustdoc::broken_intra_doc_links,
    reason = "folded from the app scaffold store; v3 DDL stays byte for byte"
)]

//! SQLite store backed by the application's one shared database.
//!
//! Opening the file applies the v3 cache schema, the extension tables, and
//! `sc_cron_schedules` on that `SharedDb`. It does not create `widgets` or
//! `sc_cron_schedule`.

mod cache_schema;
mod codec;
mod error;
mod location;
mod lock;
mod registry;
mod sql;
mod store;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub use cache_schema::{
    APPLIED_SINCE_SQL, APPLIED_SINCE_UNHINTED_SQL, HAS_ENTRIES_SINCE_SQL,
    HAS_ENTRIES_SINCE_UNHINTED_SQL, SC_CRON_SCHEDULE_VERSION_KEY, SCHEMA_VERSION,
};
/// Records `identity` for the next open of `path`.
///
/// `service::Stores::open` cannot take the identity: that constructor belongs
/// to the scaffold and does not grow a parameter in this sprint. The daemon
/// loads the identity from the beads files and primes this path immediately
/// before the open. The open removes the entry. A later open of the same path
/// sees nothing unless it was primed again, and two opens of one path depend
/// on that remove happening. The map is process-wide because the open path
/// does not carry the value. A poisoned lock is recovered, so a panic in one
/// open does not leave the identity stuck.
pub fn prime_identity(path: &Path, identity: DatabaseIdentity) {
    primed()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(path.to_path_buf(), identity);
}

fn primed() -> &'static Mutex<HashMap<PathBuf, DatabaseIdentity>> {
    static PRIMED: OnceLock<Mutex<HashMap<PathBuf, DatabaseIdentity>>> = OnceLock::new();
    PRIMED.get_or_init(|| Mutex::new(HashMap::new()))
}

fn take_primed(path: &Path) -> Option<DatabaseIdentity> {
    primed()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(path)
}

pub use bd_cache_model::{BdKey, CacheStore, DrainLock};
pub use location::{
    BEADS_DIR_ENV, BeadsDirError, BeadsDirOverride, CacheLocation, ConfigLoadError,
    DEFAULT_CACHE_DIR, DatabaseIdentity, DoltDatabase, LoadedConfig, MAX_CONFIG_BYTES, ProjectId,
    REPO_CONFIG_FILE, beads_dir, load_repo_config, load_repo_config_with, read_bounded,
};
pub use lock::FlockDrainLock;
pub use sql::Connection;
pub use store::{
    BUSY_TIMEOUT, ClaimedConnection, LegacyScheduleRow, READ_DATING_THRESHOLD, SqliteStore,
    last_ingest_lock_hold,
};

use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use sc_storage::StorageError;
pub mod engine_schema;

use engine_schema::{EngineStore, RowRecord, StoreTarget, TableName};

#[doc(inline)]
pub use engine_schema::{OpenConfig, StoreCode, StoreError};

/// Opens the application SQLite database.
///
/// # Errors
///
/// Returns [`StoreError`] when the path is not a SQLite filesystem path or the
/// file cannot be opened. This does not create a `widgets` table.
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError> {
    Store::connect(config).await
}

/// Checks that the shared database accepts a statement.
///
/// # Errors
///
/// Returns [`StoreError`] when the writer connection cannot run the probe.
pub async fn probe(store: &Store) -> Result<(), StoreError> {
    let db = store.database();
    tokio::task::spawn_blocking(move || db.apply_schema("SELECT 1"))
        .await
        .map_err(|error| {
            StoreError::new(StoreCode::Connection, error.to_string()).with_source(error)
        })?
        .map_err(StoreError::from)
}

/// Application SQLite database. One process uses one file.
#[derive(Debug, Clone)]
pub struct Store {
    cache: SqliteStore,
}

pub(crate) struct LogSqlite;

impl SqliteObservability for LogSqlite {
    fn emit(&self, event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        sc_beads::logging::tracing::warn!(
            action = event.action,
            outcome = event.outcome.as_str(),
            message = %event.message,
            code = ?event.error_code,
            "sqlite storage event"
        );
        Ok(())
    }
}

impl EngineStore for Store {
    fn open(
        cfg: &OpenConfig,
    ) -> impl std::future::Future<Output = Result<Self, StoreError>> + Send {
        Self::connect(cfg)
    }

    async fn read_rows(&self, table: &TableName) -> Result<Vec<RowRecord>, StoreError> {
        Err(unknown_table(table))
    }

    async fn write_rows(&self, table: &TableName, rows: &[RowRecord]) -> Result<(), StoreError> {
        let _ = rows;
        Err(unknown_table(table))
    }
}

impl Store {
    /// Shares the application database with the scheduler.
    #[must_use]
    pub fn database(&self) -> SharedDb {
        self.cache.database()
    }

    /// The installed cache store. Cloning it does not open another file.
    #[must_use]
    pub fn cache(&self) -> SqliteStore {
        self.cache.clone()
    }

    async fn connect(config: &OpenConfig) -> Result<Self, StoreError> {
        let StoreTarget::SqlitePath(path) = &config.target else {
            return Err(StoreError::new(
                StoreCode::Connection,
                "sqlite OpenConfig must be a filesystem path, not a database URL",
            ));
        };
        let database_path = path.clone();
        let _clear_primed = ClearPrimed(database_path.clone());
        let parent_is_file = database_path
            .parent()
            .is_some_and(|dir| !dir.as_os_str().is_empty() && dir.exists() && !dir.is_dir());
        if parent_is_file {
            // A path whose parent is not a directory fails in SharedDb, and
            // that classification is the scaffold's open error.
            let opened = tokio::task::spawn_blocking({
                let database_path = database_path.clone();
                move || {
                    SharedDb::new(
                        database_path,
                        Arc::new(LogSqlite),
                        SharedReadPoolConfig::default(),
                    )
                }
            })
            .await
            .map_err(|error| {
                StoreError::new(StoreCode::Connection, error.to_string()).with_source(error)
            })?
            .map_err(|error| {
                let mapped = StoreError::from(error.clone());
                mapped.with_source(error)
            })?;
            let _ = opened;
            return Err(StoreError::new(
                StoreCode::Connection,
                "a blocked parent opened a database",
            ));
        }
        let primed = take_primed(&database_path);
        let cache = tokio::task::spawn_blocking(move || match primed {
            Some(identity) => SqliteStore::open_at(&database_path, &identity),
            None => SqliteStore::open_fresh(&database_path),
        })
        .await
        .map_err(|error| {
            StoreError::new(StoreCode::Connection, error.to_string()).with_source(error)
        })?
        .map_err(cache_store_error)?;
        Ok(Self { cache })
    }

    #[cfg(test)]
    async fn journal_mode(&self) -> Result<String, StoreError> {
        let path = self.cache.path().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let db = rusqlite::Connection::open(&path)
                .map_err(|error| StoreError::new(StoreCode::Query, error.to_string()))?;
            db.query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .map_err(|error| StoreError::new(StoreCode::Query, error.to_string()))
        })
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?
    }
}

/// Removes a primed identity when `connect` returns, including the early path
/// that used to leave the entry in the process-global map.
struct ClearPrimed(PathBuf);

impl Drop for ClearPrimed {
    fn drop(&mut self) {
        let _ = take_primed(&self.0);
    }
}

fn cache_store_error(error: bd_cache_model::CacheError) -> StoreError {
    use bd_cache_model::CacheError;
    let code = match &error {
        CacheError::SchemaVersion { .. } => StoreCode::SchemaVersion,
        CacheError::WrongDatabase { .. } => StoreCode::WrongDatabase,
        CacheError::StoreInUse { .. } => StoreCode::StoreInUse,
        CacheError::ScheduleInvalid { .. } => StoreCode::ScheduleInvalid,
        CacheError::NotFound { .. } => StoreCode::NotFound,
        CacheError::StoreFailed { .. } => StoreCode::Query,
        _ => StoreCode::Unclassified,
    };
    StoreError::new(code, error.to_string()).with_source(error)
}

fn unknown_table(table: &TableName) -> StoreError {
    StoreError::new(StoreCode::NotFound, format!("unknown table {table}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_storage::StorageErrorKind;

    fn database_path(dir: &std::path::Path) -> PathBuf {
        dir.join("application.db")
    }

    async fn empty() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = open(&OpenConfig::sqlite(database_path(dir.path())))
            .await
            .expect("open");
        (dir, store)
    }

    #[tokio::test]
    async fn open_creates_no_widget_table_and_uses_wal() {
        let (dir, store) = empty().await;
        let mode = store.journal_mode().await.expect("journal");
        assert_eq!(mode, "wal");
        let path = database_path(dir.path());
        let connection = rusqlite::Connection::open(&path).expect("inspect");
        let mut statement = connection
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .expect("sqlite_master");
        let names: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .expect("rows")
            .map(|name| name.expect("name"))
            .collect();
        assert!(
            !names.iter().any(|name| name == "widgets"),
            "widget table was created: {names:?}"
        );
    }

    #[test]
    fn producer_errors_keep_constraint_and_timeout_classification() {
        for (cause_kind, retryable, expected) in [
            (StorageErrorKind::Constraint, false, StoreCode::Conflict),
            (StorageErrorKind::Timeout, false, StoreCode::Unavailable),
            (StorageErrorKind::Conflict, true, StoreCode::Unavailable),
        ] {
            let cause = sc_storage::StorageError::new(
                cause_kind,
                "TEST.CAUSE",
                "original operation failed",
                retryable,
                "inspect the operation",
            );
            assert_eq!(StoreError::from(cause).code, expected);
        }
    }

    #[tokio::test]
    async fn open_failure_preserves_storage_classification() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("not-a-directory");
        std::fs::write(&blocker, b"x").expect("blocker");
        let path = blocker.join("application.db");
        let cause = SharedDb::new(&path, Arc::new(LogSqlite), SharedReadPoolConfig::default())
            .expect_err("producer rejects blocked parent");
        assert_eq!(cause.kind(), StorageErrorKind::Other);
        assert_eq!(cause.code(), "STO.INVALID");
        let err = open(&OpenConfig::sqlite(path)).await.expect_err("open");
        assert_eq!(err.code, StoreCode::Unclassified);
        assert_eq!(err.message, cause.to_string());
        assert!(err.to_string().starts_with("STORE.UNCLASSIFIED:"));
        assert!(!err.code.is_retryable());
    }

    #[tokio::test]
    async fn read_and_write_reject_unknown_tables() {
        let (_dir, store) = empty().await;
        let table = TableName::new("paired").expect("table");
        let error = store.read_rows(&table).await.expect_err("read");
        assert_eq!(error.code, StoreCode::NotFound);
        let error = store.write_rows(&table, &[]).await.expect_err("write");
        assert_eq!(error.code, StoreCode::NotFound);
    }
}
