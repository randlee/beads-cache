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

//! The generated daemon owns the logging configuration at its public boundary.

#[test]
fn logging_config_accepts_logsettings_json() {
    let mut config: serde_json::Value =
        serde_json::from_str(include_str!("../../../config/default.json")).expect("default config");
    config["logging"] = serde_json::json!({
        "level": "Info", "logRoot": "/logs", "enableFileSink": true, "enableConsoleSink": false
    });
    let parsed: daemon::AppConfig = serde_json::from_value(config.clone()).expect("logging config");
    assert_eq!(
        parsed.logging.level,
        Some(sc_observability_types::LevelFilter::Info)
    );
    assert_eq!(
        parsed.logging.log_root.as_deref(),
        Some(std::path::Path::new("/logs"))
    );
    assert_eq!(parsed.logging.enable_file_sink, Some(true));
    assert_eq!(parsed.logging.enable_console_sink, Some(false));
    config["logging"]["retainedLogPolicy"] = serde_json::json!({});
    assert!(serde_json::from_value::<daemon::AppConfig>(config).is_err());
}
