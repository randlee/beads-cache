#![allow(
    missing_docs,
    missing_debug_implementations,
    redundant_imports,
    dead_code,
    clippy::all,
    clippy::pedantic,
    clippy::map_err_ignore,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "folded scaffold tests keep their existing style"
)]

//! Migration, beads `FileSource`, and schedule verbs on the daemon.

use std::path::Path;

use bd_cache_api::{ApiError, ErrorKind};
use bd_cache_model::CacheError;

const SIX: &str = "0 0 * * * *";
const FIVE: &str = "0 0 * * *";

fn legacy(path: &Path, rows: &[(&str, &str, i64, &str)]) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(concat!(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        include_str!("fixtures/sc_cron_schedule.sql"),
    ))
    .unwrap();
    conn.pragma_update(None, "user_version", 3).unwrap();
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('sc_cron_schedule_version', '2')",
        [],
    )
    .unwrap();
    for (name, expr, enabled, payload) in rows {
        conn.execute(
            "INSERT INTO sc_cron_schedule
                (generation, name, expr, timeout_ms, jitter_ms, payload, created_at, next_run_at, enabled)
             VALUES (1, ?1, ?2, 1000, 0, ?3, '2026-10-01T12:00:00Z', '2026-10-02T12:00:00Z', ?4)",
            rusqlite::params![name, expr, payload, enabled],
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

fn interpreter(dir: &Path) -> std::path::PathBuf {
    // CreateProcess runs this path directly. A `#!/bin/sh` file is not a Win32
    // image, so the import check fails before Python would. The Unix stub is
    // unchanged. Cargo's env var keeps the bin name's hyphens, as the other
    // integration tests do (`CARGO_BIN_EXE_bd-cache-daemon`).
    #[cfg(windows)]
    {
        let _ = dir;
        return std::path::PathBuf::from(env!("CARGO_BIN_EXE_bd-cache-import-ok"));
    }
    #[cfg(not(windows))]
    {
        let path = dir.join("python-stub");
        std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn five_field_migration_changes_nothing_and_schedule_set_repairs_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("legacy.sqlite3");
    let python = interpreter(root.path());
    let builtin_payload = r#"{"target":"builtin","budget_ms":25000,"hook_reserve_ms":5000}"#;
    let python_payload = serde_json::json!({
        "target": "python",
        "interpreter": python,
        "module": "pkg.sync",
        "cache_path": &path,
        "timeout_ms": 60_000,
    })
    .to_string();
    legacy(
        &path,
        &[
            ("bd-cache.sync.builtin", FIVE, 1, builtin_payload),
            ("bd-cache.sync.python", SIX, 0, &python_payload),
        ],
    );
    let before_mode = journal_mode(&path);
    let err = daemon::migrate::migrate_schedules(&path).unwrap_err();
    assert_invalid(&err);
    assert!(
        err.detail().contains("bd-cache.sync.builtin=0 0 * * *"),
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
    let runtime = runtime();
    let open_err = runtime
        .block_on(daemon::open_application_database(path.clone()))
        .unwrap_err()
        .to_string();
    assert!(open_err.contains("BD_CACHE.SCHEDULE_INVALID"), "{open_err}");

    runtime
        .block_on(daemon::set_schedule(path.clone(), "0 0 0 * * *"))
        .unwrap();
    assert!(has_table(&path, "sc_cron_schedule"));
    assert!(!has_table(&path, "sc_cron_schedules"));
    let expr: String = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT expr FROM sc_cron_schedule WHERE name = 'bd-cache.sync.builtin'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(expr, "0 0 0 * * *");
    let still = runtime
        .block_on(daemon::open_application_database(path.clone()))
        .unwrap_err()
        .to_string();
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
    let python = interpreter(root.path());
    let rejected = daemon::set_schedule(path.clone(), FIVE)
        .await
        .unwrap_err()
        .to_string();
    assert!(rejected.contains("BD_CACHE.SCHEDULE_INVALID"), "{rejected}");
    assert!(rejected.contains(FIVE), "{rejected}");
    assert!(!has_table(&path, "sc_cron_schedule"));
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    daemon::set_schedule_enabled(path.clone(), false)
        .await
        .unwrap();
    daemon::use_python(
        path.clone(),
        python.clone(),
        "pkg.sync",
        None,
        Vec::new(),
        Some("@daily".to_owned()),
    )
    .await
    .unwrap();
    let shown = daemon::show_schedule(path.clone()).await.unwrap();
    assert!(
        shown.iter().any(|row| {
            row.name == "bd-cache.sync.python" && row.expr == "@daily" && row.enabled
        })
    );
    let python_rejected = daemon::use_python(
        path.clone(),
        python,
        "pkg.sync",
        None,
        Vec::new(),
        Some(FIVE.to_owned()),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(
        python_rejected.contains("BD_CACHE.SCHEDULE_INVALID"),
        "{python_rejected}"
    );
    daemon::use_builtin(path.clone()).await.unwrap();
    assert!(daemon::clear_schedule(path.clone()).await.unwrap());
    let shown = daemon::show_schedule(path).await.unwrap();
    assert!(!shown.iter().any(|row| row.name == "bd-cache.sync.builtin"));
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

#[test]
fn the_v2_writer_checks_reject_a_contradictory_enabled_flag() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("legacy.sqlite3");
    legacy(&path, &[]);
    let err = rusqlite::Connection::open(&path).unwrap().execute(
        "INSERT INTO sc_cron_schedule
            (generation, name, expr, timeout_ms, jitter_ms, payload, created_at, next_run_at, enabled)
         VALUES (1, 'n', '0 0 * * * *', 1000, 0, '{}', '2026-10-01T12:00:00Z', '2026-10-02T12:00:00Z', 2)",
        [],
    );
    assert!(err.is_err(), "the v2 CHECK must refuse enabled=2");
}

#[test]
fn present_toml_strips_a_bd_key() {
    let root = tempfile::tempdir().unwrap();
    let beads = root.path().join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(
        beads.join("metadata.json"),
        r#"{"dolt_database":"dev","project_id":"p-1"}"#,
    )
    .unwrap();
    std::fs::write(
        beads.join("bd-cache.toml"),
        "bd = \"ignored\"\ncall_timeout_s = 12\n",
    )
    .unwrap();
    let loaded = daemon::beads_files::load(root.path()).unwrap();
    assert!(loaded.bd_key_stripped);
    assert_eq!(loaded.config.call_timeout_s, Some(12));
}

#[tokio::test]
async fn identity_mismatch_is_wrong_database() {
    let root = tempfile::tempdir().unwrap();
    let beads = root.path().join(".beads");
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(
        beads.join("metadata.json"),
        r#"{"dolt_database":"dev","project_id":"p-1"}"#,
    )
    .unwrap();
    daemon::open_workspace(root.path().to_path_buf())
        .await
        .unwrap();
    std::fs::write(
        beads.join("metadata.json"),
        r#"{"dolt_database":"dev","project_id":"p-2"}"#,
    )
    .unwrap();
    let err = daemon::open_workspace(root.path().to_path_buf())
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("BD_CACHE.WRONG_DATABASE"), "{err}");
}

#[test]
fn beads_dir_selects_that_directory() {
    let root = tempfile::tempdir().unwrap();
    let repo = root.path().join("repo");
    let beads = root.path().join("beads");
    std::fs::create_dir_all(repo.join(".beads")).unwrap();
    std::fs::create_dir_all(&beads).unwrap();
    std::fs::write(
        repo.join(".beads").join("metadata.json"),
        r#"{"dolt_database":"dev","project_id":"p-1"}"#,
    )
    .unwrap();
    std::fs::write(
        beads.join("metadata.json"),
        r#"{"dolt_database":"other","project_id":"p-9"}"#,
    )
    .unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "beads_dir_child", "--ignored", "--nocapture"])
        .env("BEADS_DIR", &beads)
        .env("BDC_REPO", &repo)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(
        stdout.contains("other.bd-cache.sqlite3"),
        "{stdout}{stderr}"
    );
}

#[test]
#[ignore = "child of beads_dir_selects_that_directory"]
fn beads_dir_child() {
    let Ok(repo) = std::env::var("BDC_REPO") else {
        return;
    };
    let loaded = daemon::beads_files::load(Path::new(&repo)).unwrap();
    println!("{}", loaded.cache_path.display());
}

#[tokio::test]
async fn a_failed_second_schedule_step_rolls_the_first_back() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fresh.sqlite3");
    let python = interpreter(root.path());
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    daemon::use_python(
        path.clone(),
        python,
        "pkg.sync",
        None,
        Vec::new(),
        Some("@daily".to_owned()),
    )
    .await
    .unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE step_count(n INTEGER);
             INSERT INTO step_count VALUES (0);
             CREATE TRIGGER fail_second BEFORE UPDATE ON sc_cron_schedules
             WHEN (SELECT n FROM step_count) >= 1
             BEGIN
               SELECT RAISE(ROLLBACK, 'second step');
             END;
             CREATE TRIGGER count_step AFTER UPDATE ON sc_cron_schedules
             BEGIN
               UPDATE step_count SET n = n + 1;
             END;",
        )
        .unwrap();
    let err = daemon::use_builtin(path.clone())
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("BD_CACHE.STORE_FAILED"), "{err}");
    let shown = daemon::show_schedule(path).await.unwrap();
    let builtin = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.builtin")
        .unwrap();
    let python = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.python")
        .unwrap();
    assert!(!builtin.enabled);
    assert!(python.enabled);
}

#[tokio::test]
async fn schedule_rows_reopen_in_name_order() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fresh.sqlite3");
    let python = interpreter(root.path());
    daemon::use_python(
        path.clone(),
        python,
        "pkg.sync",
        None,
        Vec::new(),
        Some("@daily".to_owned()),
    )
    .await
    .unwrap();
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    let inserted: Vec<String> = rusqlite::Connection::open(&path)
        .unwrap()
        .prepare("SELECT name FROM sc_cron_schedules ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        inserted,
        [
            "bd-cache.sync.python".to_owned(),
            "bd-cache.sync.builtin".to_owned()
        ]
    );
    let first = daemon::show_schedule(path.clone()).await.unwrap();
    let again = daemon::show_schedule(path).await.unwrap();
    assert_eq!(again, first);
    assert_eq!(
        again
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["bd-cache.sync.builtin", "bd-cache.sync.python"]
    );
    assert_eq!(again[0].expr, SIX);
    assert!(!again[0].enabled, "a new built-in row stays disabled");
    assert_eq!(again[1].expr, "@daily");
    assert!(again[1].enabled, "the Python row stays enabled");
}

#[tokio::test]
async fn a_new_builtin_row_is_disabled_while_python_stays_enabled() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fresh.sqlite3");
    let python = interpreter(root.path());
    daemon::use_python(
        path.clone(),
        python,
        "pkg.sync",
        None,
        Vec::new(),
        Some("@daily".to_owned()),
    )
    .await
    .unwrap();
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    let shown = daemon::show_schedule(path).await.unwrap();
    let builtin = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.builtin")
        .unwrap();
    let python = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.python")
        .unwrap();
    assert!(!builtin.enabled);
    assert!(python.enabled);

    let fresh = tempfile::tempdir().unwrap();
    let path = fresh.path().join("fresh.sqlite3");
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    let shown = daemon::show_schedule(path.clone()).await.unwrap();
    assert!(
        shown
            .iter()
            .any(|row| row.name == "bd-cache.sync.builtin" && row.enabled)
    );

    let python = interpreter(fresh.path());
    daemon::set_schedule_enabled(path.clone(), false)
        .await
        .unwrap();
    daemon::use_python(
        path.clone(),
        python,
        "pkg.sync",
        None,
        Vec::new(),
        Some("@daily".to_owned()),
    )
    .await
    .unwrap();
    daemon::set_schedule(path.clone(), SIX).await.unwrap();
    let shown = daemon::show_schedule(path.clone()).await.unwrap();
    let builtin = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.builtin")
        .unwrap();
    let python = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.python")
        .unwrap();
    assert!(!builtin.enabled, "an existing built-in row keeps its flag");
    assert!(python.enabled);

    let updated = rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE sc_cron_schedules
             SET body = json_set(body, '$.enabled', json('true'))
             WHERE name = 'bd-cache.sync.builtin'",
            [],
        )
        .unwrap();
    assert_eq!(updated, 1);
    daemon::set_schedule(path.clone(), "0 30 * * * *")
        .await
        .unwrap();
    let shown = daemon::show_schedule(path).await.unwrap();
    let builtin = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.builtin")
        .unwrap();
    let python = shown
        .iter()
        .find(|row| row.name == "bd-cache.sync.python")
        .unwrap();
    assert!(builtin.enabled);
    assert_eq!(builtin.expr, "0 30 * * * *");
    assert!(
        !python.enabled,
        "a built-in row written enabled disables Python in the same transaction"
    );
}

fn enabled_flags(path: &Path) -> Vec<(String, i64)> {
    let conn = rusqlite::Connection::open(path).unwrap();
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
}

#[test]
fn a_python_enabled_source_stays_python_enabled() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("legacy.sqlite3");
    let python = interpreter(root.path());
    let builtin_payload = r#"{"target":"builtin","budget_ms":25000,"hook_reserve_ms":5000}"#;
    let python_payload = serde_json::json!({
        "target": "python",
        "interpreter": python,
        "module": "pkg.sync",
        "cache_path": &path,
        "timeout_ms": 60_000,
    })
    .to_string();
    legacy(
        &path,
        &[
            ("bd-cache.sync.builtin", SIX, 0, builtin_payload),
            ("bd-cache.sync.python", SIX, 1, &python_payload),
        ],
    );
    daemon::migrate::migrate_schedules(&path).unwrap();
    assert_eq!(
        enabled_flags(&path),
        vec![
            ("bd-cache.sync.builtin".to_owned(), 0),
            ("bd-cache.sync.python".to_owned(), 1),
        ]
    );
}

#[test]
fn a_zero_enabled_source_stays_disabled() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("legacy.sqlite3");
    let python = interpreter(root.path());
    let builtin_payload = r#"{"target":"builtin","budget_ms":25000,"hook_reserve_ms":5000}"#;
    let python_payload = serde_json::json!({
        "target": "python",
        "interpreter": python,
        "module": "pkg.sync",
        "cache_path": &path,
        "timeout_ms": 60_000,
    })
    .to_string();
    legacy(
        &path,
        &[
            ("bd-cache.sync.builtin", SIX, 0, builtin_payload),
            ("bd-cache.sync.python", SIX, 0, &python_payload),
        ],
    );
    daemon::migrate::migrate_schedules(&path).unwrap();
    assert_eq!(
        enabled_flags(&path),
        vec![
            ("bd-cache.sync.builtin".to_owned(), 0),
            ("bd-cache.sync.python".to_owned(), 0),
        ]
    );
}

#[tokio::test]
async fn a_corrupt_schedule_body_is_named_by_get_and_is_not_served() {
    for body in ["not json", "{}"] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("fresh.sqlite3");
        daemon::set_schedule(path.clone(), SIX).await.unwrap();
        let good_id: i64 = rusqlite::Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT id FROM sc_cron_schedules WHERE name = 'bd-cache.sync.builtin'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute(
                "INSERT INTO sc_cron_schedules (name, body) VALUES ('bd-cache.sync.bad', ?1)",
                [body],
            )
            .unwrap();
        let bad_id: i64 = rusqlite::Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT id FROM sc_cron_schedules WHERE name = 'bd-cache.sync.bad'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let db = daemon::service::Stores::open(path.clone())
            .await
            .unwrap()
            .sqlite_database();
        for _ in 0..2 {
            let err = sc_storage::Reader::<sc_cron::Schedule>::get(
                &db,
                &[sc_storage::StorageValue::Integer(bad_id)],
            )
            .await
            .expect_err(body);
            assert!(err.to_string().contains("CRON.ROW"), "{body}: {err}");
        }
        let good = sc_storage::Reader::<sc_cron::Schedule>::get(
            &db,
            &[sc_storage::StorageValue::Integer(good_id)],
        )
        .await
        .expect(body)
        .expect(body);
        assert_eq!(good.name, "bd-cache.sync.builtin");
        assert_eq!(good.cron.as_str(), SIX);
        drop(db);
        let shown = daemon::show_schedule(path).await.unwrap_err().to_string();
        assert!(shown.contains("BD_CACHE.STORE_FAILED"), "{body}: {shown}");
    }
}
