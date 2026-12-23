//! SQLite store backed by the application's shared database.

use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use sc_storage::StorageError;
use schema::StoreTarget;
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{path::PathBuf, sync::Arc};

pub use schema::{OpenConfig, StoreCode, StoreError};

#[derive(Debug, Clone)]
pub struct Store {
    db: SharedDb,
    path: PathBuf,
}

struct LogSqlite;
impl SqliteObservability for LogSqlite {
    fn emit(&self, event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        tracing::warn!(action = event.action, outcome = event.outcome.as_str(), message = %event.message, code = ?event.error_code, "sqlite storage event");
        Ok(())
    }
}

/// Opens the application SQLite database.
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError> {
    Store::connect(config).await
}

/// Checks that the database can be queried.
pub async fn probe(store: &Store) -> Result<(), StoreError> {
    let options = SqliteConnectOptions::new().filename(&store.path);
    let mut connection = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?;
    sqlx::query("SELECT 1")
        .execute(&mut connection)
        .await
        .map_err(|error| StoreError::new(StoreCode::Query, error.to_string()))?;
    connection
        .close()
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))
}

impl Store {
    /// Shares the application database with the scheduler.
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
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                StoreError::from(
                    StorageError::invalid(format!(
                        "failed to create sqlite parent directory {}: {error}",
                        parent.display()
                    ))
                    .with_source(error),
                )
            })?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?;
        connection
            .close()
            .await
            .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?;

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
            path: path.clone(),
        })
    }
}

/// Pure blocked-state prototype.
pub mod blocked;
