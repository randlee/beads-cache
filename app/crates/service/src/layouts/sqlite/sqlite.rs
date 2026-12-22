include!("../common.rs");
include!("../store_map.rs");

use std::path::PathBuf;


/// SQLite-only stores. There is no adaptor.
#[derive(Debug, Clone)]
pub struct Stores {
    sqlite: store_sqlite::Store,
}

impl Stores {
    /// Shares the application's SQLite database with its scheduler.
    pub fn sqlite_database(&self) -> sc_runtime_db_sqlite::SharedDb {
        self.sqlite.database()
    }

    /// Opens the SQLite file at `path`.
    ///
    /// Constructs `OpenConfig { url }` for this store. `url` is that filesystem
    /// path. A relative path is already joined to the instance root by the daemon.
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
