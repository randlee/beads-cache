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

//! The daemon opens one SQLite file: v3 tables, extensions, and `sc_cron_schedules`.

use std::path::Path;

#[tokio::test]
async fn one_file_has_v3_tables_cron_schedules_and_not_widgets() {
    let root = tempfile::tempdir().expect("root");
    let path = root.path().join("application.sqlite3");
    daemon::open_application_database(path.clone())
        .await
        .expect("daemon open");

    let names = table_names(&path);
    for required in [
        "meta",
        "beads",
        "edges",
        "journal",
        "sync_state",
        "sc_cron_schedules",
    ] {
        assert!(
            names.iter().any(|name| name == required),
            "{required} missing from {names:?}"
        );
    }
    for forbidden in ["widgets", "sc_cron_schedule"] {
        assert!(
            !names.iter().any(|name| name == forbidden),
            "{forbidden} exists in {names:?}"
        );
    }
    let version: i32 = rusqlite::Connection::open(&path)
        .expect("inspect")
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version");
    assert_eq!(version, 3);

    let siblings: Vec<_> = sqlite3_files(root.path())
        .into_iter()
        .filter(|candidate| candidate != &path)
        .collect();
    assert!(
        siblings.is_empty(),
        "second sqlite database created: {siblings:?}"
    );
}

#[test]
fn default_config_does_not_name_widgets_db() {
    let text = include_str!("../../../config/default.json");
    assert!(
        !text.contains("widgets.db"),
        "config/default.json still names widgets.db"
    );
}

#[test]
fn missing_scaffold_config_is_not_the_beads_file() {
    let root = tempfile::tempdir().expect("root");
    let beads = root.path().join(".beads");
    std::fs::create_dir(&beads).expect("beads dir");
    std::fs::write(beads.join("bd-cache.toml"), "database = \"widgets.db\"\n")
        .expect("beads config");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_bd-cache-daemon"))
        .current_dir(root.path())
        .env_clear()
        .output()
        .expect("daemon");
    assert!(
        !output.status.success(),
        "daemon started without scaffold config"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = stderr
        .lines()
        .find(|line| line.starts_with("ENVELOPE "))
        .unwrap_or_else(|| panic!("startup failure was not an envelope: {stderr}"));
    let body = line
        .strip_prefix("ENVELOPE ")
        .unwrap_or_else(|| panic!("startup failure was not an envelope: {stderr}"));
    let envelope: serde_json::Value = serde_json::from_str(body)
        .unwrap_or_else(|error| panic!("envelope was not JSON: {error}: {stderr}"));
    let code = envelope
        .pointer("/error/code")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let message = envelope
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    // JSON stores one backslash as two characters. The decoded message is the
    // path the process printed, with this platform's separator.
    let scaffold = Path::new("config")
        .join("default.json")
        .display()
        .to_string();
    assert_eq!(
        code, "CFG.MISSING_DEFAULT",
        "scaffold loader did not report the missing file: {stderr}"
    );
    assert!(
        message.contains(&scaffold),
        "missing-file report did not name the scaffold file: {message}"
    );
    assert!(
        !message.contains("bd-cache.toml"),
        "loader treated the beads file as scaffold config: {message}"
    );
    assert!(!root.path().join("widgets.db").exists());
}

fn table_names(path: &Path) -> Vec<String> {
    let connection = rusqlite::Connection::open(path).expect("open database");
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .expect("sqlite_master");
    statement
        .query_map([], |row| row.get(0))
        .expect("rows")
        .map(|name| name.expect("name"))
        .collect()
}

fn sqlite3_files(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .expect("read dir")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().and_then(|extension| extension.to_str()) == Some("sqlite3") {
                Some(path)
            } else {
                None
            }
        })
        .collect()
}
