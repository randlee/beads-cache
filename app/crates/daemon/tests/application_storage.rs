//! The daemon opens one SQLite file and creates `sc_cron_schedules` on it.

use std::path::Path;

#[tokio::test]
async fn one_file_has_cron_schedules_and_not_the_widget_or_cache_tables() {
    let root = tempfile::tempdir().expect("root");
    let path = root.path().join("application.sqlite3");
    daemon::open_application_database(path.clone())
        .await
        .expect("daemon open");

    let names = table_names(&path);
    assert!(
        names.iter().any(|name| name == "sc_cron_schedules"),
        "sc_cron_schedules missing from {names:?}"
    );
    for forbidden in ["widgets", "meta", "beads", "edges", "journal", "sync_state"] {
        assert!(
            !names.iter().any(|name| name == forbidden),
            "{forbidden} exists in {names:?}"
        );
    }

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
    assert!(
        stderr.contains("CFG.MISSING_DEFAULT"),
        "scaffold loader did not report the missing file: {stderr}"
    );
    assert!(
        stderr.contains("config/default.json"),
        "missing-file report did not name the scaffold file: {stderr}"
    );
    assert!(
        !stderr.contains("bd-cache.toml"),
        "loader treated the beads file as scaffold config: {stderr}"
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
