//! Migration, beads `FileSource`, and schedule verbs on the daemon.

use std::path::Path;

use bd_cache_api::{ApiError, ErrorKind};
use bd_cache_model::CacheError;

const SIX: &str = "0 0 * * * *";
const FIVE: &str = "0 0 * * *";

fn legacy(path: &Path, rows: &[(&str, &str, i64)]) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE sc_cron_schedule (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            generation INTEGER NOT NULL,
            name TEXT NOT NULL UNIQUE,
            expr TEXT NOT NULL,
            timeout_ms INTEGER NOT NULL,
            jitter_ms INTEGER NOT NULL,
            payload TEXT NOT NULL,
            created_at TEXT NOT NULL,
            next_run_at TEXT,
            last_run_at TEXT,
            last_outcome TEXT,
            ended_at TEXT,
            stop_reason TEXT,
            enabled INTEGER NOT NULL
         );",
    )
    .unwrap();
    conn.pragma_update(None, "user_version", 3).unwrap();
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('sc_cron_schedule_version', '2')",
        [],
    )
    .unwrap();
    for (name, expr, enabled) in rows {
        conn.execute(
            "INSERT INTO sc_cron_schedule
                (generation, name, expr, timeout_ms, jitter_ms, payload, created_at, next_run_at, enabled)
             VALUES (1, ?1, ?2, 1000, 0, '{}', '2026-10-01T12:00:00Z', '2026-10-02T12:00:00Z', ?3)",
            rusqlite::params![name, expr, enabled],
        )
        .unwrap();
    }
}

fn journal_mode(path: &Path) -> String {
    rusqlite::Connection::open(path)
        .unwrap()
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap()
}

fn user_version(path: &Path) -> i32 {
    rusqlite::Connection::open(path)
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

fn has_table(path: &Path, name: &str) -> bool {
    rusqlite::Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
        > 0
}

fn assert_invalid(err: &CacheError) {
    let api = ApiError::from(err.clone());
    assert_eq!(err.code(), "BD_CACHE.SCHEDULE_INVALID");
    assert_eq!(api.kind(), ErrorKind::InvalidInput);
    assert_eq!(api.kind().as_str(), "invalid_input");
    assert_ne!(err.code(), "BD_CACHE.SCHEMA_VERSION");
}

#[test]
fn five_field_migration_changes_nothing_and_schedule_set_repairs_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("legacy.sqlite3");
    legacy(
        &path,
        &[
            ("bd-cache.sync.builtin", SIX, 1),
            ("bd-cache.sync.python", FIVE, 0),
        ],
    );
    let before_mode = journal_mode(&path);
    let err = daemon::migrate::migrate_schedules(&path).unwrap_err();
    assert_invalid(&err);
    assert!(
        err.detail().contains("bd-cache.sync.python=0 0 * * *"),
        "{}",
        err.detail()
    );
    assert!(
        !err.detail().contains("0 0 * * * * *"),
        "must not prepend a field"
    );
    assert_eq!(user_version(&path), 3);
    assert_eq!(journal_mode(&path), before_mode);
    assert!(has_table(&path, "sc_cron_schedule"));
    assert!(!has_table(&path, "sc_cron_schedules"));
    let open_err = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(daemon::open_application_database(path.clone()))
        .unwrap_err();
    assert!(open_err.contains("BD_CACHE.SCHEDULE_INVALID"), "{open_err}");

    daemon::migrate::repair_schedule_expr(&path, "bd-cache.sync.python", "0 0 0 * * *").unwrap();
    assert!(has_table(&path, "sc_cron_schedule"));
    assert!(!has_table(&path, "sc_cron_schedules"));
    let expr: String = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT expr FROM sc_cron_schedule WHERE name = 'bd-cache.sync.python'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(expr, "0 0 0 * * *");
    let still = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(daemon::open_application_database(path.clone()))
        .unwrap_err();
    assert!(still.contains("BD_CACHE.SCHEDULE_INVALID"), "{still}");

    daemon::migrate::migrate_schedules(&path).unwrap();
    assert_eq!(user_version(&path), 3);
    assert!(!has_table(&path, "sc_cron_schedule"));
    assert!(has_table(&path, "sc_cron_schedules"));
    let enabled: Vec<(String, i64)> = {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let mut statement = conn
            .prepare(
                "SELECT name, json_extract(body, '$.enabled') FROM sc_cron_schedules ORDER BY name",
            )
            .unwrap();
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    assert_eq!(
        enabled,
        vec![
            ("bd-cache.sync.builtin".to_owned(), 1),
            ("bd-cache.sync.python".to_owned(), 0),
        ]
    );
}

#[tokio::test]
async fn schedule_verbs_reject_five_fields_and_write_sc_cron_schedules() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fresh.sqlite3");
    let rejected = daemon::set_schedule(path.clone(), FIVE).await.unwrap_err();
    assert!(rejected.contains("BD_CACHE.SCHEDULE_INVALID"), "{rejected}");
    assert!(rejected.contains(FIVE), "{rejected}");
    assert!(!has_table(&path, "sc_cron_schedule"));
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    daemon::set_schedule_enabled(path.clone(), false)
        .await
        .unwrap();
    daemon::use_python(path.clone(), "@daily").await.unwrap();
    let shown = daemon::show_schedule(path.clone()).await.unwrap();
    assert!(shown.iter().any(|(name, expr, enabled)| {
        name == "bd-cache.sync.python" && expr == "@daily" && *enabled
    }));
    let python_rejected = daemon::use_python(path.clone(), FIVE).await.unwrap_err();
    assert!(
        python_rejected.contains("BD_CACHE.SCHEDULE_INVALID"),
        "{python_rejected}"
    );
    daemon::use_builtin(path.clone(), "0 0 0 * * *")
        .await
        .unwrap();
    assert!(daemon::clear_schedule(path.clone()).await.unwrap());
    let shown = daemon::show_schedule(path).await.unwrap();
    assert!(
        !shown
            .iter()
            .any(|(name, _, _)| name == "bd-cache.sync.builtin")
    );
}

#[tokio::test]
async fn missing_toml_uses_metadata_identity() {
    let root = tempfile::tempdir().unwrap();
    let beads = root.path().join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(
        beads.join("metadata.json"),
        r#"{"dolt_database":"dev","project_id":"p-1","extra":true}"#,
    )
    .unwrap();
    daemon::open_workspace(root.path().to_path_buf())
        .await
        .unwrap();
    let cache = root.path().join(".bd-cache").join("dev.bd-cache.sqlite3");
    let project: String = rusqlite::Connection::open(&cache)
        .unwrap()
        .query_row(
            "SELECT value FROM meta WHERE key = 'project_id'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(project, "p-1");
}
