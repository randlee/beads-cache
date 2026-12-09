//! Synchronous SQL over one [`SharedDb`](sc_runtime_db_sqlite::SharedDb).
//!
//! The cache store's statements stay in their original shape. This module runs
//! them on the scaffold database: one writer transaction at a time, parameters
//! bound as storage values, and `PRAGMA` only through `apply_schema`.

#![expect(
    dead_code,
    reason = "rusqlite-compatible surface kept for the copied store statements"
)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use sc_runtime_db_sqlite::{SharedDb, SqlReader, SqlWriter};
use sc_storage::{StorageError, StorageValue, Transactional};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};

/// `SQLITE_ERROR`, matching the code the store treats as a missing index.
pub mod ffi {
    /// The primary result code for a SQL error.
    pub const SQLITE_ERROR: i32 = 1;
    /// The primary result code for a locked database.
    pub const SQLITE_BUSY: i32 = 5;
}

/// Flags accepted by the scalar-function stub. The shared database does not
/// install SQL functions; callers learn that from the error.
pub mod functions {
    /// Placeholder flag. No function is registered.
    #[derive(Debug, Clone, Copy)]
    pub struct FunctionFlags;

    impl FunctionFlags {
        /// The UTF-8 flag the old store passed when it registered a probe.
        pub const SQLITE_UTF8: Self = Self;
    }
}

/// Trace types the old connection tests named. The shared database does not
/// emit statement traces.
pub mod trace {
    /// A statement event the store no longer receives.
    #[derive(Debug)]
    pub enum TraceEvent<'a> {
        /// A statement and its expanded SQL.
        Stmt((), &'a str),
    }

    /// Trace mask. Empty means tracing is off.
    #[derive(Debug, Clone, Copy)]
    pub struct TraceEventCodes;

    impl TraceEventCodes {
        /// Statement traces.
        pub const SQLITE_TRACE_STMT: Self = Self;
        /// No traces.
        pub const EMPTY: Self = Self;

        /// No traces.
        #[must_use]
        pub const fn empty() -> Self {
            Self::EMPTY
        }
    }
}

/// How [`Connection::transaction_with_behavior`] is asked to begin.
///
/// The shared database has one immediate transaction. Both variants use it.
#[derive(Debug, Clone, Copy)]
pub enum TransactionBehavior {
    /// The store's writes.
    Immediate,
    /// Deferred is not offered; the call still begins immediately.
    Deferred,
}

/// A SQLite failure code the store matches on.
#[derive(Debug, Clone, Copy)]
pub struct Failure {
    /// The extended result code, or the primary code when that is all we have.
    pub extended_code: i32,
}

/// A statement failure.
#[derive(Debug)]
pub enum Error {
    /// SQLite refused the statement. The string is its message.
    SqliteFailure(Failure, Option<String>),
    /// `query_row` found nothing.
    QueryReturnedNoRows,
    /// A column could not become the requested type.
    FromSqlConversionFailure(usize, String),
    /// The column's type is not the requested type.
    InvalidColumnType(usize, String),
    /// An integer did not fit the requested type.
    IntegralValueOutOfRange(usize, i64),
    /// The shared database cannot do what the call asked.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SqliteFailure(_, Some(message)) => f.write_str(message),
            Self::SqliteFailure(code, None) => write!(f, "sqlite error {}", code.extended_code),
            Self::QueryReturnedNoRows => f.write_str("query returned no rows"),
            Self::FromSqlConversionFailure(index, message) => {
                write!(f, "column {index}: {message}")
            }
            Self::InvalidColumnType(index, message) => {
                write!(f, "column {index} has type {message}")
            }
            Self::IntegralValueOutOfRange(index, value) => {
                write!(f, "column {index} value {value} is out of range")
            }
            Self::Unsupported(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

/// A statement result.
pub type Result<T> = std::result::Result<T, Error>;

fn storage_error(error: StorageError) -> Error {
    let message = error.to_string();
    let detail = sqlite_phrase(&message);
    let code = if detail.contains("database is locked") || message.contains("SQLITE_BUSY") {
        ffi::SQLITE_BUSY
    } else {
        ffi::SQLITE_ERROR
    };
    Error::SqliteFailure(
        Failure {
            extended_code: code,
        },
        Some(detail),
    )
}

fn sqlite_phrase(message: &str) -> String {
    let rest = message
        .split_once("DBSQ.SQLITE: ")
        .map(|(_, rest)| rest)
        .unwrap_or(message);
    rest.split(". Inspect")
        .next()
        .unwrap_or(rest)
        .trim()
        .to_owned()
}

fn from_rusqlite(error: rusqlite::Error) -> Error {
    match error {
        rusqlite::Error::SqliteFailure(code, message) => Error::SqliteFailure(
            Failure {
                extended_code: code.extended_code,
            },
            message,
        ),
        other => Error::SqliteFailure(
            Failure {
                extended_code: ffi::SQLITE_ERROR,
            },
            Some(other.to_string()),
        ),
    }
}

fn to_sql_value(value: &StorageValue) -> Result<rusqlite::types::Value> {
    Ok(match value {
        StorageValue::Null => rusqlite::types::Value::Null,
        StorageValue::Integer(value) => rusqlite::types::Value::Integer(*value),
        StorageValue::Real(value) => rusqlite::types::Value::Real(*value),
        StorageValue::Text(value) => rusqlite::types::Value::Text(value.clone()),
        StorageValue::Blob(value) => rusqlite::types::Value::Blob(value.clone()),
        _ => {
            return Err(Error::Unsupported(
                "the storage value has no SQLite binding".to_owned(),
            ));
        }
    })
}

fn from_sql_value(value: rusqlite::types::Value) -> StorageValue {
    match value {
        rusqlite::types::Value::Null => StorageValue::Null,
        rusqlite::types::Value::Integer(value) => StorageValue::Integer(value),
        rusqlite::types::Value::Real(value) => StorageValue::Real(value),
        rusqlite::types::Value::Text(value) => StorageValue::Text(value),
        rusqlite::types::Value::Blob(value) => StorageValue::Blob(value),
    }
}

fn read_on(
    reader: &Mutex<rusqlite::Connection>,
    sql: &str,
    params: &[StorageValue],
) -> Result<ExecOut> {
    let connection = reader.lock().unwrap_or_else(|error| error.into_inner());
    let mut statement = connection.prepare(sql).map_err(from_rusqlite)?;
    let bound: Vec<rusqlite::types::Value> =
        params.iter().map(to_sql_value).collect::<Result<_>>()?;
    let mut rows = statement
        .query(rusqlite::params_from_iter(bound.iter()))
        .map_err(from_rusqlite)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(from_rusqlite)? {
        let width = row.as_ref().column_count();
        let mut values = Vec::with_capacity(width);
        for index in 0..width {
            values.push(from_sql_value(row.get(index).map_err(from_rusqlite)?));
        }
        out.push(values);
    }
    Ok(ExecOut {
        changes: 0,
        rows: out,
        rowid: 0,
    })
}

/// A value a statement parameter can become.
pub trait ToSql {
    /// The storage value bound for this parameter.
    fn to_sql(&self) -> StorageValue;
}

impl ToSql for str {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Text(self.to_owned())
    }
}

impl ToSql for String {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Text(self.clone())
    }
}

impl ToSql for i64 {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(*self)
    }
}

impl ToSql for i32 {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(i64::from(*self))
    }
}

impl ToSql for u32 {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(i64::from(*self))
    }
}

impl ToSql for u64 {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(i64::try_from(*self).unwrap_or(i64::MAX))
    }
}

impl ToSql for usize {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(i64::try_from(*self).unwrap_or(i64::MAX))
    }
}

impl ToSql for bool {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Integer(i64::from(*self))
    }
}

impl ToSql for f64 {
    fn to_sql(&self) -> StorageValue {
        StorageValue::Real(*self)
    }
}

impl<T: ToSql + ?Sized> ToSql for &T {
    fn to_sql(&self) -> StorageValue {
        (*self).to_sql()
    }
}

impl<T: ToSql> ToSql for Option<T> {
    fn to_sql(&self) -> StorageValue {
        match self {
            Some(value) => value.to_sql(),
            None => StorageValue::Null,
        }
    }
}

/// Parameters of one statement.
pub trait Params {
    /// Bound values, in order.
    fn to_values(&self) -> Vec<StorageValue>;
}

impl<T: ToSql, const N: usize> Params for [T; N] {
    fn to_values(&self) -> Vec<StorageValue> {
        self.iter().map(ToSql::to_sql).collect()
    }
}

impl Params for () {
    fn to_values(&self) -> Vec<StorageValue> {
        Vec::new()
    }
}

impl Params for Vec<StorageValue> {
    fn to_values(&self) -> Vec<StorageValue> {
        self.clone()
    }
}

impl<T: Params + ?Sized> Params for &T {
    fn to_values(&self) -> Vec<StorageValue> {
        (*self).to_values()
    }
}

/// `params!(a, b)` builds the parameter list the statement binds.
#[macro_export]
macro_rules! params {
    () => {
        ()
    };
    ($($param:expr),+ $(,)?) => {{
        let values: ::std::vec::Vec<::sc_storage::StorageValue> = ::std::vec![
            $($crate::sql::ToSql::to_sql(&$param)),+
        ];
        values
    }};
}
pub use crate::params;

/// A column position. Integer literals are `i32`; named code uses `usize`.
pub trait ColumnIndex {
    /// The zero-based column.
    ///
    /// # Errors
    ///
    /// Returns an error when the index is negative.
    fn index(self) -> Result<usize>;
}

impl ColumnIndex for usize {
    fn index(self) -> Result<usize> {
        Ok(self)
    }
}

impl ColumnIndex for i32 {
    fn index(self) -> Result<usize> {
        usize::try_from(self).map_err(|_| {
            Error::FromSqlConversionFailure(0, format!("column index {self} is negative"))
        })
    }
}

/// A column value read back into a Rust type.
pub trait FromSql: Sized {
    /// Converts `value`.
    ///
    /// # Errors
    ///
    /// Returns a conversion error when `value` is not this type.
    fn from_sql(value: &StorageValue) -> Result<Self>;
}

impl FromSql for i64 {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        match value {
            StorageValue::Integer(n) => Ok(*n),
            other => Err(Error::InvalidColumnType(0, format!("{other:?}"))),
        }
    }
}

impl FromSql for i32 {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        let n = i64::from_sql(value)?;
        i32::try_from(n).map_err(|_| Error::IntegralValueOutOfRange(0, n))
    }
}

impl FromSql for u32 {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        let n = i64::from_sql(value)?;
        u32::try_from(n).map_err(|_| Error::IntegralValueOutOfRange(0, n))
    }
}

impl FromSql for u64 {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        let n = i64::from_sql(value)?;
        u64::try_from(n).map_err(|_| Error::IntegralValueOutOfRange(0, n))
    }
}

impl FromSql for usize {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        let n = i64::from_sql(value)?;
        usize::try_from(n).map_err(|_| Error::IntegralValueOutOfRange(0, n))
    }
}

impl FromSql for f64 {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        match value {
            StorageValue::Real(n) => Ok(*n),
            StorageValue::Integer(n) => Ok(*n as f64),
            other => Err(Error::InvalidColumnType(0, format!("{other:?}"))),
        }
    }
}

impl FromSql for bool {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        Ok(i64::from_sql(value)? != 0)
    }
}

impl FromSql for String {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        match value {
            StorageValue::Text(text) => Ok(text.clone()),
            other => Err(Error::InvalidColumnType(0, format!("{other:?}"))),
        }
    }
}

impl<T: FromSql> FromSql for Option<T> {
    fn from_sql(value: &StorageValue) -> Result<Self> {
        if matches!(value, StorageValue::Null) {
            Ok(None)
        } else {
            T::from_sql(value).map(Some)
        }
    }
}

/// One result row.
#[derive(Debug)]
pub struct Row {
    values: Vec<StorageValue>,
}

impl Row {
    /// Column `idx` as `T`.
    ///
    /// # Errors
    ///
    /// Returns an error when the index is past the row or the value cannot
    /// become `T`.
    pub fn get<I, T: FromSql>(&self, idx: I) -> Result<T>
    where
        I: ColumnIndex,
    {
        let idx = idx.index()?;
        let value = self.values.get(idx).ok_or_else(|| {
            Error::FromSqlConversionFailure(idx, format!("column {idx} is not in this row"))
        })?;
        T::from_sql(value).map_err(|error| match error {
            Error::InvalidColumnType(_, message) => Error::InvalidColumnType(idx, message),
            Error::IntegralValueOutOfRange(_, n) => Error::IntegralValueOutOfRange(idx, n),
            other => other,
        })
    }
}

/// Rows from [`Statement::query`].
pub struct Rows {
    inner: std::vec::IntoIter<Row>,
}

impl Rows {
    /// The next row, if any.
    ///
    /// # Errors
    ///
    /// This iterator does not fail. The result matches the old call shape.
    pub fn next(&mut self) -> Result<Option<Row>> {
        Ok(self.inner.next())
    }
}

/// Rows already mapped by the caller's closure.
pub struct MappedRows<T> {
    inner: std::vec::IntoIter<Result<T>>,
}

impl<T> Iterator for MappedRows<T> {
    type Item = Result<T>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// `optional()` turns "no rows" into `Ok(None)`.
pub trait OptionalExtension<T> {
    /// `Ok(None)` when the statement returned no rows.
    ///
    /// # Errors
    ///
    /// Returns the original error when it is not a missing row.
    fn optional(self) -> Result<Option<T>>;
}

impl<T> OptionalExtension<T> for Result<T> {
    fn optional(self) -> Result<Option<T>> {
        match self {
            Ok(value) => Ok(Some(value)),
            Err(Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

struct ExecOut {
    changes: u64,
    rows: Vec<Vec<StorageValue>>,
    rowid: i64,
}

enum Cmd {
    Exec {
        sql: String,
        params: Vec<StorageValue>,
        reply: oneshot::Sender<Result<ExecOut>>,
    },
    Finish {
        commit: bool,
        done: oneshot::Sender<Result<()>>,
    },
}

struct Session {
    cmd: mpsc::Sender<Cmd>,
}

/// One shared database spoken to with blocking calls.
pub struct Connection {
    db: SharedDb,
    runtime: Option<Runtime>,
    /// Committed reads. `SharedDb`'s raw reader is crate-private, so a
    /// query-only connection reads WAL snapshots without taking the writer
    /// lock. Writes stay on `db`.
    reader: Option<Mutex<rusqlite::Connection>>,
    active: RefCell<Option<Session>>,
    user_version: Cell<i32>,
    busy_timeout_ms: Cell<i64>,
    pending_user_version: Cell<Option<i32>>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("user_version", &self.user_version.get())
            .field("busy_timeout_ms", &self.busy_timeout_ms.get())
            .finish_non_exhaustive()
    }
}

impl Connection {
    /// Opens `path` on a new shared database.
    ///
    /// # Errors
    ///
    /// Returns the storage error when the file cannot be opened, or a runtime
    /// error when the worker threads cannot start.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let db = SharedDb::new(
            path.as_ref(),
            Arc::new(crate::LogSqlite),
            sc_runtime_db_sqlite::SharedReadPoolConfig::default(),
        )
        .map_err(storage_error)?;
        let mut connection = Self::from_shared(db)?;
        let reader = rusqlite::Connection::open_with_flags(
            path.as_ref(),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(from_rusqlite)?;
        reader
            .busy_timeout(std::time::Duration::from_millis(0))
            .map_err(from_rusqlite)?;
        let _ = reader.pragma_update(None, "query_only", "ON");
        connection.reader = Some(Mutex::new(reader));
        Ok(connection)
    }

    /// Opens a private in-memory database.
    ///
    /// # Errors
    ///
    /// Returns an error when the database or its runtime cannot start.
    pub fn open_in_memory() -> Result<Self> {
        let db = SharedDb::open_in_memory_with_observability(Arc::new(crate::LogSqlite))
            .map_err(storage_error)?;
        Self::from_shared(db)
    }

    /// Adopts an already-open shared database. No second file is opened.
    ///
    /// # Errors
    ///
    /// Returns an error when the worker runtime cannot start.
    pub fn from_shared(db: SharedDb) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|error| Error::Unsupported(error.to_string()))?;
        Ok(Self {
            db,
            runtime: Some(runtime),
            reader: None,
            active: RefCell::new(None),
            user_version: Cell::new(0),
            busy_timeout_ms: Cell::new(5_000),
            pending_user_version: Cell::new(None),
        })
    }

    fn runtime(&self) -> &Runtime {
        self.runtime
            .as_ref()
            .expect("the worker runtime stays until the connection drops")
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // The daemon drops this connection on its async runtime. Dropping a
        // Tokio runtime there panics, so the runtime is dropped on a thread.
        if let Some(runtime) = self.runtime.take() {
            let _ = std::thread::Builder::new()
                .name("bd-cache-runtime-drop".to_owned())
                .spawn(move || drop(runtime));
        }
    }
}

impl Connection {
    /// The shared database. Cloning it does not open another file.
    #[must_use]
    pub fn shared(&self) -> SharedDb {
        self.db.clone()
    }

    /// Remembers a `user_version` read before this connection existed.
    pub fn set_known_user_version(&self, version: i32) {
        self.user_version.set(version);
    }

    /// Opens flags are accepted so the old call sites compile. The shared
    /// database is always the writer plus its reader pool.
    ///
    /// # Errors
    ///
    /// As [`Connection::open`].
    pub fn open_with_flags(path: impl AsRef<std::path::Path>, _flags: OpenFlags) -> Result<Self> {
        Self::open(path)
    }

    /// Sets the writer busy timeout and remembers it for later reads.
    ///
    /// # Errors
    ///
    /// Returns an error when `PRAGMA busy_timeout` cannot be applied.
    pub fn busy_timeout(&self, timeout: std::time::Duration) -> Result<()> {
        let ms = i64::try_from(timeout.as_millis()).unwrap_or(i64::MAX);
        self.busy_timeout_ms.set(ms);
        if self.active.borrow().is_some() {
            return Ok(());
        }
        self.db
            .apply_schema(&format!("PRAGMA busy_timeout = {ms}"))
            .map_err(storage_error)
    }

    /// Runs one statement.
    ///
    /// # Errors
    ///
    /// Returns the statement error.
    pub fn execute<P: Params>(&self, sql: &str, params: P) -> Result<usize> {
        let out = self.dispatch(sql, params.to_values())?;
        usize::try_from(out.changes).map_err(|_| {
            Error::IntegralValueOutOfRange(0, i64::try_from(out.changes).unwrap_or(i64::MAX))
        })
    }

    /// Runs each statement in `sql`.
    ///
    /// # Errors
    ///
    /// Returns the first statement error.
    pub fn execute_batch(&self, sql: &str) -> Result<()> {
        for statement in split_sql(sql) {
            self.execute(&statement, ())?;
        }
        Ok(())
    }

    /// Prepares `sql`. Preparation is the text; execution binds parameters.
    ///
    /// # Errors
    ///
    /// This does not touch the database, so it does not fail.
    pub fn prepare(&self, sql: &str) -> Result<Statement<'_>> {
        Ok(Statement {
            conn: self,
            sql: sql.to_owned(),
        })
    }

    /// Same as [`Connection::prepare`]. The shared database caches its own statements.
    ///
    /// # Errors
    ///
    /// As [`Connection::prepare`].
    pub fn prepare_cached(&self, sql: &str) -> Result<Statement<'_>> {
        self.prepare(sql)
    }

    /// Runs a query expected to return one row.
    ///
    /// # Errors
    ///
    /// Returns [`Error::QueryReturnedNoRows`] when there is no row, or the
    /// statement error.
    pub fn query_row<P, F, T>(&self, sql: &str, params: P, map: F) -> Result<T>
    where
        P: Params,
        F: FnOnce(&Row) -> Result<T>,
    {
        self.prepare(sql)?.query_row(params, map)
    }

    /// Reads one pragma value.
    ///
    /// # Errors
    ///
    /// Returns an error when the pragma is not one this connection records.
    pub fn pragma_query_value<T, F>(&self, _schema: Option<()>, name: &str, map: F) -> Result<T>
    where
        F: FnOnce(&Row) -> Result<T>,
    {
        let row = self.pragma_row(name)?;
        map(&row)
    }

    /// Sets a pragma. `user_version` during a transaction is applied at commit.
    ///
    /// # Errors
    ///
    /// Returns an error when the pragma cannot be applied.
    pub fn pragma_update(
        &self,
        _schema: Option<()>,
        name: &str,
        value: impl PragmaValue,
    ) -> Result<()> {
        self.apply_pragma(name, &value.pragma_text())
    }

    /// Sets a pragma and reads it back.
    ///
    /// # Errors
    ///
    /// As [`Connection::pragma_update`].
    pub fn pragma_update_and_check<T, F>(
        &self,
        schema: Option<()>,
        name: &str,
        value: impl PragmaValue,
        map: F,
    ) -> Result<T>
    where
        F: FnOnce(&Row) -> Result<T>,
    {
        self.pragma_update(schema, name, value)?;
        self.pragma_query_value(schema, name, map)
    }

    /// Begins the one writer transaction.
    ///
    /// # Errors
    ///
    /// Returns an error when a transaction is already open or the writer
    /// cannot begin one.
    pub fn transaction(&self) -> Result<Transaction<'_>> {
        self.transaction_with_behavior(TransactionBehavior::Immediate)
    }

    /// Same as [`Connection::transaction`]. The shared database has no deferred mode.
    ///
    /// # Errors
    ///
    /// As [`Connection::transaction`].
    pub fn unchecked_transaction(&self) -> Result<Transaction<'_>> {
        self.transaction()
    }

    /// Begins a transaction. Behavior is always the writer's immediate transaction.
    ///
    /// # Errors
    ///
    /// As [`Connection::transaction`].
    pub fn transaction_with_behavior(
        &self,
        _behavior: TransactionBehavior,
    ) -> Result<Transaction<'_>> {
        self.begin_session()?;
        Ok(Transaction {
            conn: self,
            committed: Cell::new(false),
        })
    }

    /// The rowid of the last insert on the open transaction, else on a fresh read.
    ///
    /// # Errors
    ///
    /// Returns the statement error.
    pub fn last_insert_rowid(&self) -> i64 {
        self.query_row("SELECT last_insert_rowid()", (), |row| row.get(0))
            .unwrap_or(0)
    }

    /// Scalar functions are not installed on the shared database.
    ///
    /// # Errors
    ///
    /// Always returns [`Error::Unsupported`].
    pub fn create_scalar_function<F, T>(
        &self,
        _name: &str,
        _args: i32,
        _flags: functions::FunctionFlags,
        _function: F,
    ) -> Result<()>
    where
        F: FnMut(&FunctionContext) -> Result<T>,
    {
        Err(Error::Unsupported(
            "the shared database does not install SQL functions".to_owned(),
        ))
    }

    /// Statement traces are not available on the shared database.
    ///
    /// # Errors
    ///
    /// Always returns [`Error::Unsupported`].
    pub fn trace_v2<F>(&self, _mask: trace::TraceEventCodes, _hook: Option<F>) -> Result<()>
    where
        F: FnMut(trace::TraceEvent<'_>),
    {
        Err(Error::Unsupported(
            "the shared database does not emit statement traces".to_owned(),
        ))
    }

    fn pragma_row(&self, name: &str) -> Result<Row> {
        let key = name.trim().to_ascii_lowercase();
        let value = match key.as_str() {
            "user_version" => StorageValue::Integer(i64::from(
                self.pending_user_version
                    .get()
                    .unwrap_or_else(|| self.user_version.get()),
            )),
            "busy_timeout" => StorageValue::Integer(self.busy_timeout_ms.get()),
            "journal_mode" => StorageValue::Text("wal".to_owned()),
            other => {
                return Err(Error::Unsupported(format!(
                    "pragma {other} is not read through the shared database"
                )));
            }
        };
        Ok(Row {
            values: vec![value],
        })
    }

    fn apply_pragma(&self, name: &str, value: &str) -> Result<()> {
        let key = name.trim().to_ascii_lowercase();
        match key.as_str() {
            "user_version" => {
                let version = value.parse::<i32>().map_err(|_| {
                    Error::Unsupported(format!("user_version {value} is not an integer"))
                })?;
                if self.active.borrow().is_some() {
                    self.pending_user_version.set(Some(version));
                    return Ok(());
                }
                self.db
                    .apply_schema(&format!("PRAGMA user_version = {version}"))
                    .map_err(storage_error)?;
                self.user_version.set(version);
                Ok(())
            }
            "busy_timeout" => {
                let ms = value.parse::<i64>().unwrap_or(0);
                self.busy_timeout(std::time::Duration::from_millis(
                    u64::try_from(ms).unwrap_or(0),
                ))
            }
            "journal_mode" => {
                if self.active.borrow().is_some() {
                    return Ok(());
                }
                self.db
                    .apply_schema(&format!("PRAGMA journal_mode = {value}"))
                    .map_err(storage_error)?;
                Ok(())
            }
            other => Err(Error::Unsupported(format!(
                "pragma {other} is not set through the shared database"
            ))),
        }
    }

    fn dispatch(&self, sql: &str, params: Vec<StorageValue>) -> Result<ExecOut> {
        if let Some(pragma) = pragma_statement(sql) {
            return self.dispatch_pragma(&pragma);
        }
        if let Some(session) = self.active.borrow().as_ref() {
            return session.call(sql, params);
        }
        if is_ddl(sql) {
            self.db.apply_schema(sql).map_err(storage_error)?;
            return Ok(ExecOut {
                changes: 0,
                rows: Vec::new(),
                rowid: 0,
            });
        }
        self.autocommit(sql, params)
    }

    fn dispatch_pragma(&self, sql: &str) -> Result<ExecOut> {
        let rest = sql.trim()["PRAGMA".len()..].trim();
        let rest = rest.trim_start_matches("main.").trim();
        if let Some((name, value)) = rest.split_once('=') {
            self.apply_pragma(
                name.trim(),
                value.trim().trim_matches('"').trim_matches('\''),
            )?;
            return Ok(ExecOut {
                changes: 0,
                rows: Vec::new(),
                rowid: 0,
            });
        }
        let row = self.pragma_row(rest.trim().trim_matches(';'))?;
        Ok(ExecOut {
            changes: 0,
            rows: vec![row.values],
            rowid: 0,
        })
    }

    fn autocommit(&self, sql: &str, params: Vec<StorageValue>) -> Result<ExecOut> {
        if is_read(sql)
            && let Some(reader) = &self.reader
        {
            return read_on(reader, sql, &params);
        }
        let db = self.db.clone();
        let sql = sql.to_owned();
        let stored = Arc::new(Mutex::new(None));
        let stored_in = Arc::clone(&stored);
        self.runtime().block_on(async move {
            db.transaction(move |tx| {
                let stored_in = Arc::clone(&stored_in);
                let sql = sql.clone();
                let params = params.clone();
                Box::pin(async move {
                    let result = run_statement(tx, &sql, &params).await?;
                    *stored_in
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(result);
                    Ok(())
                })
            })
            .await
            .map_err(storage_error)?;
            Ok(())
        })?;
        stored
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .ok_or_else(|| Error::Unsupported("the statement produced no result".to_owned()))
    }

    fn begin_session(&self) -> Result<()> {
        if self.active.borrow().is_some() {
            return Err(Error::Unsupported(
                "a transaction is already open on this connection".to_owned(),
            ));
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>(16);
        let (ready_tx, ready_rx) = oneshot::channel::<()>();
        let (finished_tx, finished_rx) =
            oneshot::channel::<std::result::Result<(), StorageError>>();
        let db = self.db.clone();
        let pending_done = Arc::new(Mutex::new(None));
        let pending_for_task = Arc::clone(&pending_done);
        let slot = Arc::new(Mutex::new(Some((cmd_rx, ready_tx))));
        self.runtime().spawn(async move {
            let result = db
                .transaction(move |tx| {
                    let slot = Arc::clone(&slot);
                    let pending_done = Arc::clone(&pending_for_task);
                    Box::pin(async move {
                        let (mut rx, ready) = slot
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .take()
                            .ok_or_else(|| {
                                StorageError::invalid("the transaction producer ran twice")
                            })?;
                        let _ = ready.send(());
                        loop {
                            match rx.recv().await {
                                Some(Cmd::Exec { sql, params, reply }) => {
                                    let result = run_statement(tx, &sql, &params)
                                        .await
                                        .map_err(storage_error);
                                    let _ = reply.send(result);
                                }
                                Some(Cmd::Finish { commit, done }) => {
                                    *pending_done.lock().unwrap_or_else(|e| e.into_inner()) =
                                        Some(done);
                                    return if commit {
                                        Ok(())
                                    } else {
                                        Err(StorageError::invalid("rollback"))
                                    };
                                }
                                None => {
                                    return Err(StorageError::invalid(
                                        "the transaction was dropped",
                                    ));
                                }
                            }
                        }
                    })
                })
                .await;
            if let Some(done) = pending_done
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
            {
                let _ = done.send(result.map_err(storage_error));
            } else {
                let _ = finished_tx.send(result);
            }
        });
        self.runtime().block_on(async {
            let mut started = std::pin::pin!(ready_rx);
            let mut finished = std::pin::pin!(finished_rx);
            tokio::select! {
                result = started.as_mut() => match result {
                    Ok(()) => Ok(()),
                    Err(_) => transaction_end(finished.await.unwrap_or_else(|_| {
                        Err(StorageError::invalid(
                            "the writer closed before the transaction began",
                        ))
                    })),
                },
                result = finished.as_mut() => transaction_end(result.unwrap_or_else(|_| {
                    Err(StorageError::invalid(
                        "the writer closed before the transaction began",
                    ))
                })),
            }
        })?;
        *self.active.borrow_mut() = Some(Session { cmd: cmd_tx });
        Ok(())
    }

    fn finish_session(&self, commit: bool) -> Result<()> {
        let session = self
            .active
            .borrow_mut()
            .take()
            .ok_or_else(|| Error::Unsupported("no transaction is open".to_owned()))?;
        let (done_tx, done_rx) = oneshot::channel();
        session
            .cmd
            .blocking_send(Cmd::Finish {
                commit,
                done: done_tx,
            })
            .map_err(|_| Error::Unsupported("the transaction task is gone".to_owned()))?;
        self.runtime().block_on(done_rx).map_err(|_| {
            Error::Unsupported("the transaction task dropped the result".to_owned())
        })??;
        if commit && let Some(version) = self.pending_user_version.take() {
            self.user_version.set(version);
            self.db
                .apply_schema(&format!("PRAGMA user_version = {version}"))
                .map_err(storage_error)?;
        }
        Ok(())
    }
}

impl Session {
    fn call(&self, sql: &str, params: Vec<StorageValue>) -> Result<ExecOut> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.cmd
            .blocking_send(Cmd::Exec {
                sql: sql.to_owned(),
                params,
                reply: reply_tx,
            })
            .map_err(|_| Error::Unsupported("the transaction task is gone".to_owned()))?;
        reply_rx.blocking_recv().map_err(|_| {
            Error::Unsupported("the transaction task dropped a statement".to_owned())
        })?
    }
}

fn transaction_end(finished: std::result::Result<(), StorageError>) -> Result<()> {
    match finished {
        Ok(()) => Err(Error::Unsupported(
            "the transaction ended before it began".to_owned(),
        )),
        Err(error) => Err(storage_error(error)),
    }
}

async fn run_statement(
    tx: &mut sc_runtime_db_sqlite::SqliteTx,
    sql: &str,
    params: &[StorageValue],
) -> std::result::Result<ExecOut, StorageError> {
    if let Some((statement, columns)) = split_returning(sql) {
        let changes = SqlWriter::execute(tx, statement, params).await?;
        let follow = returning_select(statement, columns);
        let bound = follow.bind(params);
        let rows = SqlReader::query(tx, &follow.sql, &bound).await?;
        return Ok(ExecOut {
            changes,
            rows,
            rowid: 0,
        });
    }
    if is_query(sql) {
        let rows = SqlReader::query(tx, sql, params).await?;
        return Ok(ExecOut {
            changes: 0,
            rows,
            rowid: 0,
        });
    }
    let changes = SqlWriter::execute(tx, sql, params).await?;
    let rowid_rows = SqlReader::query(tx, "SELECT last_insert_rowid()", &[]).await?;
    let rowid = match rowid_rows.first().and_then(|row| row.first()) {
        Some(StorageValue::Integer(id)) => *id,
        _ => 0,
    };
    Ok(ExecOut {
        changes,
        rows: Vec::new(),
        rowid,
    })
}

/// A prepared statement.
pub struct Statement<'conn> {
    conn: &'conn Connection,
    sql: String,
}

impl Statement<'_> {
    /// Runs the statement.
    ///
    /// # Errors
    ///
    /// Returns the statement error.
    pub fn execute<P: Params>(&mut self, params: P) -> Result<usize> {
        self.conn.execute(&self.sql, params)
    }

    /// Runs the query and returns its rows.
    ///
    /// # Errors
    ///
    /// Returns the statement error.
    pub fn query<P: Params>(&mut self, params: P) -> Result<Rows> {
        let out = self.conn.dispatch(&self.sql, params.to_values())?;
        Ok(Rows {
            inner: out
                .rows
                .into_iter()
                .map(|values| Row { values })
                .collect::<Vec<_>>()
                .into_iter(),
        })
    }

    /// Runs the query and maps each row.
    ///
    /// # Errors
    ///
    /// Returns the statement error. A row-mapping error is an item of the iterator.
    pub fn query_map<P, F, T>(&mut self, params: P, mut map: F) -> Result<MappedRows<T>>
    where
        P: Params,
        F: FnMut(&Row) -> Result<T>,
    {
        let out = self.conn.dispatch(&self.sql, params.to_values())?;
        let mut rows = Vec::with_capacity(out.rows.len());
        for values in out.rows {
            rows.push(map(&Row { values }));
        }
        Ok(MappedRows {
            inner: rows.into_iter(),
        })
    }

    /// One row.
    ///
    /// # Errors
    ///
    /// Returns [`Error::QueryReturnedNoRows`] when the query is empty.
    pub fn query_row<P, F, T>(&mut self, params: P, map: F) -> Result<T>
    where
        P: Params,
        F: FnOnce(&Row) -> Result<T>,
    {
        let out = self.conn.dispatch(&self.sql, params.to_values())?;
        let values = out
            .rows
            .into_iter()
            .next()
            .ok_or(Error::QueryReturnedNoRows)?;
        map(&Row { values })
    }

    /// Whether the query returns a row.
    ///
    /// # Errors
    ///
    /// Returns the statement error.
    pub fn exists<P: Params>(&mut self, params: P) -> Result<bool> {
        Ok(self.query_row(params, |_| Ok(())).optional()?.is_some())
    }

    /// The shared database does not expose statement counters.
    #[must_use]
    pub fn get_status(&self, _status: StatementStatus) -> i32 {
        0
    }
}

/// Statement counters. The shared database does not report them.
#[derive(Debug, Clone, Copy)]
pub enum StatementStatus {
    /// Virtual-machine steps.
    VmStep,
}

/// Open flags. Accepted and ignored: the shared database chooses the mode.
#[derive(Debug, Clone, Copy)]
pub struct OpenFlags {
    _private: (),
}

impl OpenFlags {
    /// Read-only is not a second connection. [`Connection::open_with_flags`]
    /// still uses the shared database.
    pub const SQLITE_OPEN_READ_ONLY: Self = Self { _private: () };
}

/// A transaction on the one writer.
pub struct Transaction<'conn> {
    conn: &'conn Connection,
    committed: Cell<bool>,
}

impl Transaction<'_> {
    /// Commits. A later drop does not roll back.
    ///
    /// # Errors
    ///
    /// Returns the writer error when the commit fails.
    pub fn commit(self) -> Result<()> {
        self.conn.finish_session(true)?;
        self.committed.set(true);
        Ok(())
    }

    /// The rowid of the last insert in this transaction.
    #[must_use]
    pub fn last_insert_rowid(&self) -> i64 {
        self.conn.last_insert_rowid()
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.committed.get() {
            let _ = self.conn.finish_session(false);
        }
    }
}

impl std::ops::Deref for Transaction<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
    }
}

/// Context passed to a scalar function. No function is ever called.
pub struct FunctionContext;

impl FunctionContext {
    /// Always fails. No connection is exposed to SQL functions.
    ///
    /// # Errors
    ///
    /// Always returns [`Error::Unsupported`].
    pub fn get_connection(&self) -> Result<ConnectionRef> {
        Err(Error::Unsupported(
            "SQL functions are not installed".to_owned(),
        ))
    }
}

/// A connection a scalar function would borrow. None is constructed.
pub struct ConnectionRef;

impl ConnectionRef {
    /// No row is read. This type is not constructed.
    ///
    /// # Errors
    ///
    /// Always returns [`Error::Unsupported`].
    pub fn query_row<T>(
        &self,
        _sql: &str,
        _params: (),
        _map: impl FnOnce(&Row) -> Result<T>,
    ) -> Result<T> {
        Err(Error::Unsupported(
            "SQL functions are not installed".to_owned(),
        ))
    }
}

/// A value that can be written into a pragma assignment.
pub trait PragmaValue {
    /// The literal placed after `=`.
    fn pragma_text(&self) -> String;
}

impl PragmaValue for i32 {
    fn pragma_text(&self) -> String {
        self.to_string()
    }
}

impl PragmaValue for &str {
    fn pragma_text(&self) -> String {
        (*self).to_owned()
    }
}

impl PragmaValue for String {
    fn pragma_text(&self) -> String {
        self.clone()
    }
}

struct FollowUp {
    sql: String,
    indexes: Vec<usize>,
}

impl FollowUp {
    fn bind(&self, params: &[StorageValue]) -> Vec<StorageValue> {
        self.indexes
            .iter()
            .filter_map(|index| params.get(*index).cloned())
            .collect()
    }
}

fn split_returning(sql: &str) -> Option<(&str, &str)> {
    let upper = sql.to_ascii_uppercase();
    let marker = " RETURNING ";
    let at = upper.find(marker)?;
    let statement = sql[..at].trim();
    let columns = sql[at + marker.len()..].trim().trim_end_matches(';').trim();
    if statement.is_empty() || columns.is_empty() {
        None
    } else {
        Some((statement, columns))
    }
}

fn returning_select(statement: &str, columns: &str) -> FollowUp {
    let upper = statement.to_ascii_uppercase();
    let table = statement.split_whitespace().nth(1).unwrap_or("journal");
    let predicate = upper
        .find(" WHERE ")
        .map(|at| statement[at + 1..].trim())
        .unwrap_or("");
    let (predicate, indexes) = positional_placeholders(predicate);
    let mut sql = format!("SELECT {columns} FROM {table}");
    if !predicate.is_empty() {
        sql.push(' ');
        sql.push_str(&predicate);
    }
    FollowUp { sql, indexes }
}

fn positional_placeholders(sql: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(sql.len());
    let mut indexes = Vec::new();
    let bytes = sql.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'?' && index + 1 < bytes.len() && bytes[index + 1].is_ascii_digit() {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if let Ok(number) = sql[start..end].parse::<usize>()
                && number >= 1
            {
                indexes.push(number - 1);
            }
            out.push('?');
            index = end;
            continue;
        }
        out.push(char::from(bytes[index]));
        index += 1;
    }
    (out, indexes)
}

fn is_read(sql: &str) -> bool {
    let word = first_word(sql);
    matches!(word.as_str(), "SELECT" | "EXPLAIN" | "VALUES")
}

fn is_query(sql: &str) -> bool {
    is_read(sql)
        || sql
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("RETURNING"))
}

fn is_ddl(sql: &str) -> bool {
    let word = first_word(sql);
    matches!(
        word.as_str(),
        "CREATE" | "ALTER" | "DROP" | "ANALYZE" | "VACUUM"
    )
}

fn pragma_statement(sql: &str) -> Option<String> {
    let trimmed = sql.trim();
    if first_word(trimmed) == "PRAGMA" {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn first_word(sql: &str) -> String {
    sql.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches(';')
        .to_ascii_uppercase()
}

fn split_sql(sql: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = sql.chars().peekable();
    let mut in_string = false;
    while let Some(ch) = chars.next() {
        if in_string {
            current.push(ch);
            if ch == '\'' {
                if chars.peek() == Some(&'\'') {
                    current.push(chars.next().unwrap_or('\''));
                } else {
                    in_string = false;
                }
            }
            continue;
        }
        if ch == '\'' {
            in_string = true;
            current.push(ch);
            continue;
        }
        if ch == ';' {
            push_statement(&mut out, &mut current);
            continue;
        }
        current.push(ch);
    }
    push_statement(&mut out, &mut current);
    out
}

fn push_statement(out: &mut Vec<String>, current: &mut String) {
    let statement = current.trim().to_owned();
    current.clear();
    if statement.is_empty() || statement.starts_with("--") {
        return;
    }
    out.push(statement);
}

/// Pins a future so the transaction producer type-checks.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
