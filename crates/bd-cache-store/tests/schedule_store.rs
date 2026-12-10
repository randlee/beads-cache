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

//! The opener seam for a file that still has v2 `sc_cron_schedule`.
//!
//! The 0.2 `CacheScheduleStore` cases stay in the root crate. This file builds
//! the same v2 row shape that writer produced and checks that ordinary open
//! refuses it. Migration is the daemon command, not this open.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a test failure"
)]

mod common;

use std::path::PathBuf;

use bd_cache_store::{SCHEMA_VERSION, SqliteStore};
use common::{TempDir, identity};
use rusqlite::Connection;

const LEGACY_SCHEDULE: &str = "\
CREATE TABLE sc_cron_schedule (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    generation   INTEGER NOT NULL CHECK (generation BETWEEN 1 AND 4294967295),
    name         TEXT    NOT NULL UNIQUE
                 CHECK (length(CAST(name AS BLOB)) BETWEEN 1 AND 128),
    expr         TEXT    NOT NULL CHECK (length(CAST(expr AS BLOB)) <= 256),
    timeout_ms   INTEGER NOT NULL CHECK (timeout_ms > 0),
    jitter_ms    INTEGER NOT NULL CHECK (jitter_ms >= 0),
    payload      TEXT    NOT NULL
                 CHECK (length(CAST(payload AS BLOB)) <= 65536),
    created_at   TEXT    NOT NULL,
    next_run_at  TEXT,
    last_run_at  TEXT,
    last_outcome TEXT,
    ended_at     TEXT,
    stop_reason  TEXT,
    enabled      INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    CHECK ((ended_at IS NULL) = (next_run_at IS NOT NULL)),
    CHECK ((ended_at IS NULL) = (stop_reason IS NULL))
);";

fn file(tmp: &TempDir) -> PathBuf {
    tmp.path().join(".bd-cache").join("testdb.bd-cache.sqlite3")
}

/// A user_version 3 cache file that still has the v2 schedule table.
fn unmigrated(path: &std::path::Path, rows: &[(&str, &str, i64)]) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(include_str!("fixtures/v3-schema.sql"))
        .unwrap();
    conn.execute_batch(LEGACY_SCHEDULE).unwrap();
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
        .unwrap();
    conn.execute(
        "INSERT INTO meta(key, value) VALUES ('sc_cron_schedule_version', '2')",
        [],
    )
    .unwrap();
    for (name, expr, enabled) in rows {
        conn.execute(
            "INSERT INTO sc_cron_schedule
                (generation, name, expr, timeout_ms, jitter_ms, payload, created_at, next_run_at, enabled)
             VALUES (1, ?1, ?2, 1000, 0, '{}', '2026-10-01T12:00:00.000000Z', '2026-10-02T12:00:00.000000Z', ?3)",
            rusqlite::params![name, expr, enabled],
        )
        .unwrap();
    }
}

fn journal_mode(path: &std::path::Path) -> String {
    Connection::open(path)
        .unwrap()
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap()
}

#[test]
fn ordinary_open_of_an_unmigrated_file_is_schedule_invalid_and_changes_nothing() {
    let tmp = TempDir::new("legacy-schedule");
    let path = file(&tmp);
    unmigrated(
        &path,
        &[
            ("bd-cache.sync.builtin", "0 0 * * * *", 1),
            ("bd-cache.sync.python", "0 0 * * *", 0),
        ],
    );
    let before = journal_mode(&path);
    let err = SqliteStore::open_at(&path, &identity()).unwrap_err();
    assert_eq!(err.code(), "BD_CACHE.SCHEDULE_INVALID");
    assert_ne!(err.code(), "BD_CACHE.SCHEMA_VERSION");
    assert_eq!(err.to_json()["field"], "cron");
    assert!(
        err.detail().contains("bd-cache.sync.builtin=0 0 * * * *"),
        "{}",
        err.detail()
    );
    assert!(
        err.detail().contains("bd-cache.sync.python=0 0 * * *"),
        "{}",
        err.detail()
    );
    let version: i32 = Connection::open(&path)
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    assert_eq!(journal_mode(&path), before);
    let names: Vec<String> = {
        let conn = Connection::open(&path).unwrap();
        let mut statement = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert!(names.iter().any(|name| name == "sc_cron_schedule"));
    assert!(!names.iter().any(|name| name == "sc_cron_schedules"));
}

#[test]
fn a_v3_file_gains_sc_cron_schedules_and_stays_at_version_3() {
    let tmp = TempDir::new("schedule-v3");
    let path = file(&tmp);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("fixtures/v3-schema.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
    }
    drop(SqliteStore::open_at(&path, &identity()).unwrap());
    let conn = Connection::open(&path).unwrap();
    let version: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    let schedules: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedules'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(schedules, 1);
    let legacy: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sc_cron_schedule'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(legacy, 0);
}
