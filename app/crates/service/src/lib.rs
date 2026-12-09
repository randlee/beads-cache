//! Application stores. The daemon opens one SQLite file through [`Stores`].
//!
//! Cron uses [`Stores::sqlite_database`]. This crate does not create the
//! widget example table.

use std::path::PathBuf;

use sc_command::{ErrorKind, OpError};

/// Failure opening the application database.
///
/// The daemon maps this into `sc_runtime::RuntimeError`. This crate does not
/// depend on `sc-runtime`.
#[derive(Debug)]
pub struct StoreOpenError {
    /// Stable code. v0.1 uses `STORE.OPEN` or the mapped store code.
    pub code: &'static str,
    /// What happened. This is the store error's message.
    pub cause: String,
    /// How to recover.
    pub recovery: &'static str,
    /// Store detail.
    pub detail: String,
}

impl std::fmt::Display for StoreOpenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&api_types::agent_line(
            self.code,
            &self.cause,
            self.recovery,
        ))
    }
}

impl std::error::Error for StoreOpenError {}

/// SQLite stores for one application file.
#[derive(Debug, Clone)]
pub struct Stores {
    sqlite: store_sqlite::Store,
}

impl Stores {
    /// Shares the application's SQLite database with its scheduler.
    #[must_use]
    pub fn sqlite_database(&self) -> sc_runtime_db_sqlite::SharedDb {
        self.sqlite.database()
    }

    /// Opens the SQLite file at `path`.
    ///
    /// A relative path is already joined to the instance root by the daemon.
    /// Opening does not create the widget example table.
    ///
    /// # Errors
    ///
    /// Returns [`StoreOpenError`] when the database cannot be opened.
    pub async fn open(path: PathBuf) -> Result<Self, StoreOpenError> {
        let config = schema::OpenConfig::sqlite(path);
        let sqlite = store_sqlite::open(&config).await.map_err(open_error)?;
        Ok(Self { sqlite })
    }

    async fn check_connectivity(&self) -> Result<(), OpError> {
        store_sqlite::probe(&self.sqlite).await.map_err(store_query)
    }
}

/// Checks that this process can reach its store.
///
/// # Errors
///
/// Returns the store's mapped [`OpError`] when the probe fails.
pub async fn ready(stores: &Stores) -> Result<(), OpError> {
    stores.check_connectivity().await
}

fn store_kind(code: schema::StoreCode) -> ErrorKind {
    match code {
        schema::StoreCode::NotFound => ErrorKind::NotFound,
        schema::StoreCode::Conflict => ErrorKind::Conflict,
        schema::StoreCode::Unavailable | schema::StoreCode::Connection => ErrorKind::Unavailable,
        schema::StoreCode::InvalidName | schema::StoreCode::Membership => ErrorKind::InvalidInput,
        schema::StoreCode::Query
        | schema::StoreCode::Migration
        | schema::StoreCode::Unclassified => ErrorKind::Internal,
        // A store code added later keeps the code from `as_str` and stays internal here.
        _ => ErrorKind::Internal,
    }
}

fn open_error(err: schema::StoreError) -> StoreOpenError {
    let code = err.code.as_str();
    let recovery = err.code.remediation();
    let detail = err.to_string();
    StoreOpenError {
        code,
        cause: err.message,
        recovery,
        detail,
    }
}

fn store_query(err: schema::StoreError) -> OpError {
    let code = err.code.as_str();
    let kind = store_kind(err.code);
    let retryable = err.code.is_retryable();
    let recovery = err.code.remediation();
    OpError::from_code(kind, code, err.message)
        .with_suggestion(recovery)
        .with_details(serde_json::json!({
            "code": code,
            "retryable": retryable,
        }))
}
