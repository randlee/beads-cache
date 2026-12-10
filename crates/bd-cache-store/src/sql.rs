//! Synchronous SQL over one [`SharedDb`](sc_runtime_db_sqlite::SharedDb).
//!
//! The cache store's statements stay in their original shape. Writes and an
//! open transaction run on the scaffold database's writer. A file's autocommit
//! `SELECT` runs on one read-only connection: the published 0.5.0 reader pool
//! only accepts a `StorageRow` select, and its writer transaction is always
//! `BEGIN IMMEDIATE`, which would make a journal check wait on a lock held
//! elsewhere (ADR-STORE-0004). `PRAGMA` is applied through `apply_schema`.

#![expect(
    dead_code,
    reason = "rusqlite-compatible surface kept for the copied store statements"
)]
#![allow(
    private_bounds,
    private_interfaces,
    reason = "the SQL traits stay crate-private; public methods take concrete callers"
)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::future::Future;
use std::mem::ManuallyDrop;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use sc_runtime_db_sqlite::{SharedDb, SqlReader, SqlWriter};
use sc_storage::{
    Filter, Query, Reader, StorageError, StorageErrorKind, StorageRow, StorageValue, Transactional,
};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};

/// `SQLITE_ERROR`, matching the code the store treats as a missing index.
pub mod ffi {
    /// The primary result code for a SQL error.
    pub const SQLITE_ERROR: i32 = 1;
    /// The primary result code for a locked database.
    pub const SQLITE_BUSY: i32 = 5;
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
    ///
    /// `kind` and `code` come from the storage error. `source` is that error,
    /// or the rusqlite error when the pool read failed before it was wrapped.
    SqliteFailure {
        /// The SQLite primary code this store still matches for a missing index.
        code: Failure,
        /// Short driver text. The cause is [`std::error::Error::source`].
        message: Option<String>,
        /// Storage classification, when the failure came from the shared database.
        kind: Option<StorageErrorKind>,
        /// Stable storage code, when the failure came from the shared database.
        storage_code: Option<&'static str>,
        /// The original error.
        source: Option<Arc<dyn std::error::Error + Send + Sync>>,
    },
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
            Self::SqliteFailure {
                message: Some(message),
                ..
            } => f.write_str(message),
            Self::SqliteFailure { code, .. } => write!(f, "sqlite error {}", code.extended_code),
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

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SqliteFailure { source, .. } => source
                .as_deref()
                .map(|error| error as &(dyn std::error::Error + 'static)),
            _ => None,
        }
    }
}

impl Error {
    /// Storage kind, when this failure was classified from one.
    #[must_use]
    pub fn storage_kind(&self) -> Option<StorageErrorKind> {
        match self {
            Self::SqliteFailure { kind, .. } => *kind,
            _ => None,
        }
    }
}

/// A statement result.
pub type Result<T> = std::result::Result<T, Error>;

fn storage_error(error: StorageError) -> Error {
    let code = match error.kind() {
        StorageErrorKind::Timeout | StorageErrorKind::Conflict | StorageErrorKind::Unavailable => {
            ffi::SQLITE_BUSY
        }
        _ => ffi::SQLITE_ERROR,
    };
    let kind = error.kind();
    let storage_code = error.code();
    let detail = sqlite_phrase(&error.to_string());
    Error::SqliteFailure {
        code: Failure {
            extended_code: code,
        },
        message: Some(detail),
        kind: Some(kind),
        storage_code: Some(storage_code),
        source: Some(Arc::new(error)),
    }
}

fn rusqlite_failure(error: rusqlite::Error) -> Error {
    let extended_code = match &error {
        rusqlite::Error::SqliteFailure(code, _) => code.extended_code,
        _ => ffi::SQLITE_ERROR,
    };
    Error::SqliteFailure {
        code: Failure { extended_code },
        message: Some(error.to_string()),
        kind: None,
        storage_code: None,
        source: Some(Arc::new(error)),
    }
}

/// Opens the file read-only. `SharedDb::new` has already created it and set WAL.
///
/// The published reader pool cannot run the store's raw SQL (`INDEXED BY`,
/// `unixepoch`, `EXISTS`, `UNION ALL`). A writer transaction is `BEGIN
/// IMMEDIATE` and would wait on a lock another connection holds. This
/// connection is `query_only`, so an autocommit `SELECT` takes a shared lock
/// and returns while that writer keeps the reserved lock (ADR-STORE-0004).
fn open_file_reads(path: &std::path::Path) -> Result<rusqlite::Connection> {
    let conn =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(rusqlite_failure)?;
    conn.pragma_update(None, "query_only", 1)
        .map_err(rusqlite_failure)?;
    conn.busy_timeout(std::time::Duration::from_millis(5_000))
        .map_err(rusqlite_failure)?;
    Ok(conn)
}

struct Bound<'a>(&'a StorageValue);

impl rusqlite::ToSql for Bound<'_> {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        use rusqlite::types::{ToSqlOutput, Value, ValueRef};
        Ok(match self.0 {
            StorageValue::Null => ToSqlOutput::Owned(Value::Null),
            StorageValue::Integer(n) => ToSqlOutput::Owned(Value::Integer(*n)),
            StorageValue::Real(n) => ToSqlOutput::Owned(Value::Real(*n)),
            StorageValue::Text(text) => ToSqlOutput::Borrowed(ValueRef::Text(text.as_bytes())),
            StorageValue::Blob(bytes) => ToSqlOutput::Borrowed(ValueRef::Blob(bytes)),
            _ => {
                return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(
                    std::io::Error::other("unsupported storage value"),
                )));
            }
        })
    }
}

fn storage_from_ref(value: rusqlite::types::ValueRef<'_>) -> Result<StorageValue> {
    use rusqlite::types::ValueRef;
    Ok(match value {
        ValueRef::Null => StorageValue::Null,
        ValueRef::Integer(n) => StorageValue::Integer(n),
        ValueRef::Real(n) => StorageValue::Real(n),
        ValueRef::Text(bytes) => StorageValue::Text(
            std::str::from_utf8(bytes)
                .map_err(|error| Error::FromSqlConversionFailure(0, error.to_string()))?
                .to_owned(),
        ),
        ValueRef::Blob(bytes) => StorageValue::Blob(bytes.to_vec()),
    })
}

/// Runs one committed read. The borrow of `conn` ends when this returns; it
/// is not held across a worker wait.
fn read_committed(
    conn: &rusqlite::Connection,
    sql: &str,
    params: &[StorageValue],
) -> Result<ExecOut> {
    let mut statement = conn.prepare_cached(sql).map_err(rusqlite_failure)?;
    let width = statement.column_count();
    let bound = params.iter().map(Bound).collect::<Vec<_>>();
    let mut rows = statement
        .query(rusqlite::params_from_iter(bound.iter()))
        .map_err(rusqlite_failure)?;
    let mut out = Vec::new();
    loop {
        let Some(row) = rows.next().map_err(rusqlite_failure)? else {
            break;
        };
        let mut values = Vec::with_capacity(width);
        for index in 0..width {
            let value = storage_from_ref(row.get_ref(index).map_err(rusqlite_failure)?)?;
            values.push(value);
        }
        out.push(values);
    }
    Ok(ExecOut {
        changes: 0,
        rows: out,
        rowid: 0,
    })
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

/// Runs `wait` off a Tokio worker.
///
/// `blocking_send` and `blocking_recv` panic when called on a worker, including
/// from a destructor when a request is cancelled. `block_in_place` moves that
/// wait onto the blocking pool.
fn off_worker<T>(wait: impl FnOnce() -> T) -> T {
    if tokio::runtime::Handle::try_current().is_err() {
        return wait();
    }
    tokio::task::block_in_place(wait)
}

/// Runs `fut` on `runtime`.
///
/// A caller that is already on a Tokio worker cannot build or `block_on` a
/// runtime. The drive hops to a thread that has no worker context.
fn drive<T: Send>(
    runtime: &tokio::runtime::Runtime,
    fut: impl std::future::Future<Output = T> + Send,
) -> T {
    if tokio::runtime::Handle::try_current().is_err() {
        return runtime.block_on(fut);
    }
    std::thread::scope(|scope| {
        scope
            .spawn(|| runtime.block_on(fut))
            .join()
            .unwrap_or_else(|error| std::panic::resume_unwind(error))
    })
}

/// One `meta` row, read through the public reader-pool `select`.
struct MetaRow {
    key: String,
    value: String,
}

impl StorageRow for MetaRow {
    const TABLE: &'static str = "meta";
    const COLUMNS: &'static [&'static str] = &["key", "value"];
    const KEY_COLUMNS: &'static [&'static str] = &["key"];

    fn encode(&self) -> std::result::Result<Vec<StorageValue>, StorageError> {
        Ok(vec![
            StorageValue::Text(self.key.clone()),
            StorageValue::Text(self.value.clone()),
        ])
    }

    fn decode(mut values: Vec<StorageValue>) -> std::result::Result<Self, StorageError> {
        let value = values.pop().unwrap_or(StorageValue::Null);
        let key = values.pop().unwrap_or(StorageValue::Null);
        let StorageValue::Text(key) = key else {
            return Err(StorageError::invalid("meta key was not text"));
        };
        let value = match value {
            StorageValue::Text(value) => value,
            StorageValue::Null => String::new(),
            _ => return Err(StorageError::invalid("meta value was not text")),
        };
        Ok(Self { key, value })
    }
}

/// A value a statement parameter can become.
pub(crate) trait ToSql {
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
pub(crate) trait Params {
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
pub(crate) trait ColumnIndex {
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
pub(crate) trait FromSql: Sized {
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
    /// The next row. Preparing and stepping these rows cannot fail: the
    /// statement already ran, and the rows are in memory.
    pub fn next(&mut self) -> Option<Row> {
        self.inner.next()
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
pub(crate) trait OptionalExtension<T> {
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
///
/// `active` is a `RefCell` because the store shares this connection behind a
/// mutex and the public methods take `&self`. The guard is dropped before
/// `drive` or `blocking_send`: the borrow does not cross the wait. `Cell`
/// holds the `Copy` counters (`user_version`, the busy timeout, and the
/// journal mode requested for this file). `journal_mode` is a `RefCell`
/// because the mode string is not `Copy`; it is also dropped before any wait.
/// `file_reads` is set at open and queried by `&self`, so it is not a `RefCell`.
pub struct Connection {
    db: SharedDb,
    /// Taken in `Drop`. There is no `Option`: the runtime exists until then.
    runtime: ManuallyDrop<Runtime>,
    active: RefCell<Option<Session>>,
    user_version: Cell<i32>,
    busy_timeout_ms: Cell<i64>,
    pending_user_version: Cell<Option<i32>>,
    /// The journal mode this connection asked SQLite for. `SharedDb::new`
    /// already sets WAL for a file and the in-memory opener uses `memory`.
    /// The published reader pool has no public `PRAGMA` read.
    journal_mode: RefCell<String>,
    /// Read-only autocommit statements for a file. Absent for an in-memory
    /// database and for an adopted shared database, which have no separate
    /// file this connection may open. Those reads use the writer transaction.
    file_reads: Option<rusqlite::Connection>,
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
        let path = path.as_ref();
        let db = SharedDb::new(
            path,
            Arc::new(crate::LogSqlite),
            sc_runtime_db_sqlite::SharedReadPoolConfig::default(),
        )
        .map_err(storage_error)?;
        let reads = open_file_reads(path)?;
        Self::from_shared_with_journal(db, "wal", Some(reads))
    }

    /// Opens a private in-memory database.
    ///
    /// # Errors
    ///
    /// Returns an error when the database or its runtime cannot start.
    pub fn open_in_memory() -> Result<Self> {
        let db = SharedDb::open_in_memory_with_observability(Arc::new(crate::LogSqlite))
            .map_err(storage_error)?;
        Self::from_shared_with_journal(db, "memory", None)
    }

    /// Adopts an already-open shared database. No second file is opened.
    ///
    /// The adopted database is a file opened by `SharedDb::new`, which sets
    /// WAL before this connection exists.
    ///
    /// # Errors
    ///
    /// Returns an error when the worker runtime cannot start.
    pub fn from_shared(db: SharedDb) -> Result<Self> {
        Self::from_shared_with_journal(db, "wal", None)
    }

    fn from_shared_with_journal(
        db: SharedDb,
        journal_mode: &str,
        file_reads: Option<rusqlite::Connection>,
    ) -> Result<Self> {
        let runtime = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    tokio::runtime::Builder::new_multi_thread()
                        .worker_threads(2)
                        .enable_all()
                        .build()
                })
                .join()
                .unwrap_or_else(|error| std::panic::resume_unwind(error))
        })
        .map_err(|error| Error::Unsupported(error.to_string()))?;
        // The published crate opens pool connections with `query_only`. That
        // flag is not readable from here: `PRAGMA` is refused on `SqlReader`,
        // and `read_with_deadline_async` is `pub(crate)`.
        Ok(Self {
            db,
            runtime: ManuallyDrop::new(runtime),
            active: RefCell::new(None),
            user_version: Cell::new(0),
            busy_timeout_ms: Cell::new(5_000),
            pending_user_version: Cell::new(None),
            journal_mode: RefCell::new(journal_mode.to_owned()),
            file_reads,
        })
    }

    fn runtime(&self) -> &Runtime {
        &self.runtime
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // The daemon drops this connection on its async runtime. Dropping a
        // Tokio runtime there panics, so the runtime is dropped on a thread.
        // SAFETY: `open` stores the runtime, and `Drop` is the only place that
        // takes it. Drop runs once, so the value is not used again.
        let runtime = unsafe { ManuallyDrop::take(&mut self.runtime) };
        let _ = std::thread::Builder::new()
            .name("bd-cache-runtime-drop".to_owned())
            .spawn(move || drop(runtime));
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

    /// Sets the writer busy timeout and remembers it for later reads.
    ///
    /// # Errors
    ///
    /// Returns an error when `PRAGMA busy_timeout` cannot be applied.
    pub fn busy_timeout(&self, timeout: std::time::Duration) -> Result<()> {
        let ms = i64::try_from(timeout.as_millis()).map_err(|_| {
            Error::Unsupported(format!(
                "busy_timeout {}ms does not fit in i64",
                timeout.as_millis()
            ))
        })?;
        self.busy_timeout_ms.set(ms);
        if let Some(reads) = &self.file_reads {
            reads.busy_timeout(timeout).map_err(rusqlite_failure)?;
        }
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
        let changes = i64::try_from(out.changes).map_err(|_| {
            Error::Unsupported(format!(
                "statement changed {} rows, which does not fit in i64",
                out.changes
            ))
        })?;
        usize::try_from(changes).map_err(|_| Error::IntegralValueOutOfRange(0, changes))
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
    /// This does not touch the database, so it cannot fail.
    pub fn prepare(&self, sql: &str) -> Statement<'_> {
        Statement {
            conn: self,
            sql: sql.to_owned(),
        }
    }

    /// Same as [`Connection::prepare`]. The shared database caches its own statements.
    pub fn prepare_cached(&self, sql: &str) -> Statement<'_> {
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
        self.prepare(sql).query_row(params, map)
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
            committed: false,
        })
    }

    /// The rowid of the last insert on the open writer transaction.
    ///
    /// # Errors
    ///
    /// Returns the statement error. A missing row is an error, not rowid 0.
    pub fn last_insert_rowid(&self) -> Result<i64> {
        self.query_row("SELECT last_insert_rowid()", (), |row| row.get(0))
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
            "journal_mode" => StorageValue::Text(self.journal_mode.borrow().clone()),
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
                let ms = value.parse::<u64>().map_err(|_| {
                    Error::Unsupported(format!("busy_timeout {value} is not a millisecond count"))
                })?;
                self.busy_timeout(std::time::Duration::from_millis(ms))
            }
            "journal_mode" => {
                if self.active.borrow().is_some() {
                    return Ok(());
                }
                self.db
                    .apply_schema(&format!("PRAGMA journal_mode = {value}"))
                    .map_err(storage_error)?;
                *self.journal_mode.borrow_mut() = value.to_ascii_lowercase();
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
        let sender = self
            .active
            .borrow()
            .as_ref()
            .map(|session| session.cmd.clone());
        if let Some(cmd) = sender {
            return Session { cmd }.call(sql, params);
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
        // A file's autocommit read must not take the reserved lock. The
        // published pool cannot run this SQL, so it uses the query-only
        // connection opened with the file. An open transaction is handled
        // before `autocommit` and stays on the writer.
        if is_read(sql)
            && let Some(reads) = &self.file_reads
        {
            return read_committed(reads, sql, &params);
        }
        // The writer transaction may retry. The statement text and parameters
        // stay in these arcs; a retry clones the pointer, not the bytes.
        let db = self.db.clone();
        let sql: Arc<str> = Arc::from(sql);
        let params: Arc<[StorageValue]> = Arc::from(params);
        let stored = Arc::new(Mutex::new(None));
        let stored_in = Arc::clone(&stored);
        drive(self.runtime(), async move {
            db.transaction(move |tx| {
                let stored_in = Arc::clone(&stored_in);
                let sql = Arc::clone(&sql);
                let params = Arc::clone(&params);
                Box::pin(async move {
                    let result = run_statement(tx, sql.as_ref(), params.as_ref()).await?;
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

    /// Reads `keys` from `meta` in one reader-pool select.
    ///
    /// # Errors
    ///
    /// Returns the storage error when the select fails.
    pub(crate) fn meta_values(&self, keys: &[&str]) -> Result<Vec<(String, String)>> {
        let db = self.db.clone();
        let values = keys
            .iter()
            .map(|key| StorageValue::Text((*key).to_owned()))
            .collect();
        let query = Query::new(Filter::all().r#in("key", values));
        let rows = drive(self.runtime(), async move {
            Reader::<MetaRow>::select(&db, &query)
                .await
                .map_err(storage_error)
        })?;
        Ok(rows.into_iter().map(|row| (row.key, row.value)).collect())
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
        drive(self.runtime(), async {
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
        off_worker(|| {
            session.cmd.blocking_send(Cmd::Finish {
                commit,
                done: done_tx,
            })
        })
        .map_err(|_| Error::Unsupported("the transaction task is gone".to_owned()))?;
        drive(self.runtime(), done_rx).map_err(|_| {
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
        off_worker(|| {
            self.cmd.blocking_send(Cmd::Exec {
                sql: sql.to_owned(),
                params,
                reply: reply_tx,
            })
        })
        .map_err(|_| Error::Unsupported("the transaction task is gone".to_owned()))?;
        off_worker(|| reply_rx.blocking_recv()).map_err(|_| {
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
        Some(_) => {
            return Err(StorageError::invalid(
                "last_insert_rowid was not an integer",
            ));
        }
        None => return Err(StorageError::invalid("last_insert_rowid returned no row")),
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
}

/// A transaction on the one writer.
///
/// `committed` is a plain `bool`. `commit` takes `self` and `Drop` takes
/// `&mut self`, so the flag does not need interior mutability.
pub struct Transaction<'conn> {
    conn: &'conn Connection,
    committed: bool,
}

impl Transaction<'_> {
    /// Commits. A later drop does not roll back.
    ///
    /// # Errors
    ///
    /// Returns the writer error when the commit fails.
    pub fn commit(mut self) -> Result<()> {
        self.conn.finish_session(true)?;
        self.committed = true;
        Ok(())
    }

    /// The rowid of the last insert in this transaction.
    ///
    /// # Errors
    ///
    /// Returns the statement error. A missing row is an error, not rowid 0.
    pub fn last_insert_rowid(&self) -> Result<i64> {
        self.conn.last_insert_rowid()
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.committed {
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

/// A value that can be written into a pragma assignment.
pub(crate) trait PragmaValue {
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
    let marker = " RETURNING ";
    let at = find_ignore_ascii(sql, marker)?;
    let statement = sql[..at].trim();
    let columns = sql[at + marker.len()..].trim().trim_end_matches(';').trim();
    if statement.is_empty() || columns.is_empty() {
        None
    } else {
        Some((statement, columns))
    }
}

fn returning_select(statement: &str, columns: &str) -> FollowUp {
    let table = statement.split_whitespace().nth(1).unwrap_or("journal");
    let predicate = find_ignore_ascii(statement, " WHERE ")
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
    first_word_is(sql, "SELECT") || first_word_is(sql, "EXPLAIN") || first_word_is(sql, "VALUES")
}

fn is_query(sql: &str) -> bool {
    is_read(sql)
        || sql
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("RETURNING"))
}

fn is_ddl(sql: &str) -> bool {
    first_word_is(sql, "CREATE")
        || first_word_is(sql, "ALTER")
        || first_word_is(sql, "DROP")
        || first_word_is(sql, "ANALYZE")
        || first_word_is(sql, "VACUUM")
}

fn pragma_statement(sql: &str) -> Option<String> {
    let trimmed = sql.trim();
    if first_word_is(trimmed, "PRAGMA") {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn first_word_is(sql: &str, word: &str) -> bool {
    sql.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches(';')
        .eq_ignore_ascii_case(word)
}

fn find_ignore_ascii(haystack: &str, needle: &str) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return None;
    }
    bytes.windows(needle.len()).position(|window| {
        window
            .iter()
            .zip(needle)
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
    })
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
