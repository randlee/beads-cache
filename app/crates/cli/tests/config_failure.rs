//! Configuration failures are reported before contacting a daemon.

use std::process::Command;

#[test]
fn malformed_config_is_stderr_and_missing_config_uses_default_transport() {
    let invalid = tempfile::tempdir().expect("temporary cwd");
    std::fs::create_dir(invalid.path().join("config")).expect("config dir");
    std::fs::write(invalid.path().join("config/default.json"), "{").expect("malformed config");
    let run = |cwd: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_bd-cache"))
            .current_dir(cwd)
            .env_clear()
            .args(["--endpoint", "invalid-endpoint", "cron", "list"])
            .output()
            .expect("run CLI")
    };
    let result = run(invalid.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).starts_with("CFG.PARSE "));

    let empty = tempfile::tempdir().expect("empty cwd");
    let result = run(empty.path());
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("TRANSPORT.INVALID_ENDPOINT"), "{stderr}");
    assert!(stderr.contains('—'), "{stderr}");
    assert!(String::from_utf8_lossy(&result.stdout).trim().is_empty());
}

#[test]
fn json_usage_and_config_failures_emit_an_envelope() {
    let usage = Command::new(env!("CARGO_BIN_EXE_bd-cache"))
        .args(["--json", "--nope"])
        .output()
        .expect("usage");
    assert!(!usage.status.success());
    let usage_stdout = String::from_utf8(usage.stdout).expect("utf-8");
    let usage_body: serde_json::Value =
        serde_json::from_str(usage_stdout.trim()).expect("envelope");
    assert_eq!(usage_body["ok"], false);
    assert_eq!(usage_body["error"]["code"], "CLI.USAGE");
    assert!(usage_body["error"]["suggested_action"].is_string());
    assert!(String::from_utf8_lossy(&usage.stderr).starts_with("CLI.USAGE "));

    let invalid = tempfile::tempdir().expect("temporary cwd");
    std::fs::create_dir(invalid.path().join("config")).expect("config dir");
    std::fs::write(invalid.path().join("config/default.json"), "{").expect("malformed config");
    let config = Command::new(env!("CARGO_BIN_EXE_bd-cache"))
        .current_dir(invalid.path())
        .env_clear()
        .args(["--json", "cron", "list"])
        .output()
        .expect("config");
    assert!(!config.status.success());
    let config_stdout = String::from_utf8(config.stdout).expect("utf-8");
    let config_body: serde_json::Value =
        serde_json::from_str(config_stdout.trim()).expect("envelope");
    assert_eq!(config_body["error"]["code"], "CFG.PARSE");
    assert!(config_body["error"]["suggested_action"].is_string());
    assert!(String::from_utf8_lossy(&config.stderr).starts_with("CFG.PARSE "));
}
