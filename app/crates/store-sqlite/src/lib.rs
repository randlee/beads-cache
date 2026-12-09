//! SQLite store backed by the application's one shared database.
//!
//! Opening the file does not create the widget example table. Application
//! tables are added by later sprints. Cron creates `sc_cron_schedules` on the
//! same handle from the daemon.

use std::sync::Arc;

#[cfg(test)]
use std::path::PathBuf;

use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use sc_storage::StorageError;
use schema::{EngineStore, RowRecord, StoreTarget, TableName};

#[doc(inline)]
pub use schema::{OpenConfig, StoreCode, StoreError};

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
    let db = store.db.clone();
    tokio::task::spawn_blocking(move || db.apply_schema("SELECT 1"))
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?
        .map_err(StoreError::from)
}

/// Application SQLite database. One process uses one file.
#[derive(Debug, Clone)]
pub struct Store {
    db: SharedDb,
    #[cfg(test)]
    path: PathBuf,
}

struct LogSqlite;

impl SqliteObservability for LogSqlite {
    fn emit(&self, event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        tracing::warn!(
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
        self.db.clone()
    }

    async fn connect(config: &OpenConfig) -> Result<Self, StoreError> {
        let StoreTarget::SqlitePath(path) = &config.target else {
            return Err(StoreError::new(
                StoreCode::Connection,
                "sqlite OpenConfig must be a filesystem path, not a database URL",
            ));
        };
        let database_path = path.clone();
        let db = tokio::task::spawn_blocking(move || {
            SharedDb::new(
                database_path,
                Arc::new(LogSqlite),
                SharedReadPoolConfig::default(),
            )
        })
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?
        .map_err(StoreError::from)?;
        Ok(Self {
            db,
            #[cfg(test)]
            path: path.clone(),
        })
    }

    #[cfg(test)]
    async fn journal_mode(&self) -> Result<String, StoreError> {
        let path = self.path.clone();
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
