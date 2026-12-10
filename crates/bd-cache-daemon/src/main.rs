//! Daemon process. Loads config, starts logging, then builds the daemon.
//!
//! Early failures print one stderr line, `ENVELOPE` plus one JSON envelope,
//! before logging exists. `/health` does not check the application database.
//! `GET /ready` does.

// rustc 1.98 needs a deeper query limit to lay out the daemon future when
// the MySQL store is generated.
#![recursion_limit = "256"]
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::needless_pass_by_value,
    reason = "folded scaffold daemon binary"
)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = daemon::APP_NAME)]
struct Args {
    /// Listen endpoint override (`uds:<path>` or `tcp:<socket-addr>`).
    #[arg(long)]
    endpoint: Option<String>,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(err) => return usage(err),
    };
    let config_name = match sc_config::AppName::new(daemon::APP_NAME) {
        Ok(name) => name,
        Err(err) => return config_exit(&err),
    };
    let mut config = match sc_config::load::<daemon::AppConfig>(config_name) {
        Ok(config) => config,
        Err(err) => return config_exit(&err),
    };
    if args.endpoint.is_some() {
        config.daemon.endpoint_flag = args.endpoint;
    }
    #[cfg(windows)]
    if config.daemon.endpoint_flag.is_none() {
        config.daemon.endpoint_flag = Some("tcp:127.0.0.1:0".to_owned());
    }
    if let Some(endpoint) = config.daemon.endpoint_flag.as_deref()
        && let Err(message) = daemon::product_endpoint(endpoint)
    {
        return startup_exit(
            sc_transport::CODE_INVALID_ENDPOINT,
            message,
            "Unix release builds use uds:<path>; Windows uses tcp:127.0.0.1:0",
        );
    }
    let transport_name = match sc_transport::AppName::new(daemon::APP_NAME) {
        Ok(name) => name,
        Err(err) => {
            return transport_exit(&err);
        }
    };
    let log_root = match log_root(&config, &transport_name) {
        Ok(path) => path,
        Err(err) => {
            return transport_exit(&err);
        }
    };
    let observability = match daemon::observability::Observability::init(
        daemon::APP_NAME,
        &config.logging,
        log_root,
    ) {
        Ok(observability) => observability,
        Err(err) => {
            return startup_exit(err.code(), &err, err.recovery());
        }
    };
    // The cache's `bd` children run here. A signal to this process has to set
    // the same shutdown flag `bdc` used to set when it spawned `bd` itself,
    // or a hanging `bd` outlives the client that was stopped. On Windows the
    // signal is Ctrl-Break: `TerminateProcess` would skip the flag, the hook
    // would not return, and its tick lease would stay until `expires_at`.
    #[cfg(any(unix, windows))]
    stop_bd_on_signal().await;
    let result = daemon::composition::run(&config, &transport_name, &observability).await;
    // `run` has joined both library users and dropped every injected handle.
    match daemon::agent_error::finish(result, observability.shutdown()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "{}",
                daemon::agent_error::startup_envelope(
                    error.code(),
                    error.cause(),
                    error.recovery()
                )
            );
            ExitCode::from(1)
        }
    }
}

/// Asks every bounded `bd` call in this process to stop when a signal arrives.
///
/// `sc-runtime` also listens, and then drains the server. This task only stores
/// the flag those calls already poll, so their process groups are killed
/// during that drain instead of sleeping out the client's deadline.
#[cfg(unix)]
async fn stop_bd_on_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        return;
    };
    let Ok(mut interrupt) = signal(SignalKind::interrupt()) else {
        return;
    };
    let Ok(mut hangup) = signal(SignalKind::hangup()) else {
        return;
    };
    tokio::spawn(async move {
        loop {
            let received = tokio::select! {
                _ = terminate.recv() => 15,
                _ = interrupt.recv() => 2,
                _ = hangup.recv() => 1,
            };
            sc_bd_cli::shutdown::request(received);
        }
    });
}

/// Asks every bounded `bd` call in this process to stop on Ctrl-C or Ctrl-Break.
///
/// Same flag as the Unix handler. The in-flight hook watches it, kills its
/// job, and `TickLease::release` deletes the holder while this process is
/// still alive.
#[cfg(windows)]
async fn stop_bd_on_signal() {
    tokio::spawn(async move {
        let mut ctrl_c = tokio::signal::windows::ctrl_c().ok();
        let mut ctrl_break = tokio::signal::windows::ctrl_break().ok();
        loop {
            let ctrl_c = async {
                match ctrl_c.as_mut() {
                    Some(signal) => {
                        signal.recv().await;
                    }
                    None => std::future::pending().await,
                }
            };
            let ctrl_break = async {
                match ctrl_break.as_mut() {
                    Some(signal) => {
                        signal.recv().await;
                    }
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = ctrl_c => {}
                () = ctrl_break => {}
            }
            // SIGINT (2): Ctrl-C and Ctrl-Break, the number `bdc` records.
            sc_bd_cli::shutdown::request(2);
        }
    });
}

fn log_root(
    config: &daemon::AppConfig,
    app: &sc_transport::AppName,
) -> Result<PathBuf, sc_transport::TransportError> {
    if let Some(root) = &config.logging.log_root {
        return Ok(root.clone());
    }
    daemon::instance_root(config, app)
}

fn transport_exit(error: &sc_transport::TransportError) -> ExitCode {
    let cause = if error.subject().is_empty() {
        error.detail()
    } else {
        error.fact_text()
    };
    eprintln!(
        "{}",
        daemon::agent_error::startup_envelope(error.code(), cause, error.recovery())
    );
    ExitCode::from(1)
}

fn startup_exit(code: &str, cause: impl std::fmt::Display, recovery: &str) -> ExitCode {
    eprintln!(
        "{}",
        daemon::agent_error::startup_envelope(code, &cause, recovery)
    );
    ExitCode::from(1)
}

// `ConfigError`'s `Display` already includes `code()` and `recovery()`.
// Pass those to `startup_exit` once so the stderr line does not repeat them.
fn config_exit(err: &sc_config::ConfigError) -> ExitCode {
    startup_exit(err.code(), err.cause(), err.recovery())
}

fn usage(err: clap::Error) -> ExitCode {
    if matches!(
        err.kind(),
        clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
    ) {
        print!("{err}");
        return ExitCode::from(u8::try_from(err.exit_code()).unwrap_or(0));
    }
    let rendered = err.to_string();
    let cause = rendered
        .lines()
        .find(|line| !line.is_empty())
        .unwrap_or("invalid arguments");
    eprintln!(
        "{}",
        daemon::agent_error::startup_envelope("CLI.USAGE", cause, "run with --help")
    );
    ExitCode::from(2)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use sc_config::ConfigError;

    fn startup_line(err: &ConfigError) -> String {
        daemon::agent_error::format_agent_error(err.code(), err.cause(), err.recovery())
    }

    fn assert_library_line(err: &ConfigError) {
        let line = startup_line(err);
        let code = err.code();
        let recovery = err.recovery();
        assert!(line.starts_with(&format!("{code} ")), "{line}");
        let (head, tail) = line
            .split_once(" — ")
            .unwrap_or_else(|| panic!("missing recovery separator: {line}"));
        assert_eq!(tail, recovery, "{line}");
        assert!(head.starts_with(code), "{line}");
        assert!(!head[code.len()..].contains(code), "{line}");
        assert!(!head.contains(recovery), "{line}");
        assert!(!line.contains("DAEMON.CONFIG"), "{line}");
        assert!(!err.cause().is_empty(), "{line}");
    }

    #[tokio::test]
    async fn runtime_failure_before_stores_releases_handles_without_waiting_for_worker() {
        let root = tempfile::tempdir().expect("instance root");
        let mut values: serde_json::Value =
            serde_json::from_str(include_str!("../../../config/default.json"))
                .expect("default config");
        values["instance_root"] = serde_json::json!(root.path());
        values["database"] = serde_json::json!("invalid-endpoint-application.db");
        let mut config: daemon::AppConfig = serde_json::from_value(values).expect("config");
        config.daemon.endpoint_flag = Some("invalid-endpoint".to_owned());
        let observability = daemon::observability::Observability::init(
            daemon::APP_NAME,
            &config.logging,
            root.path().to_path_buf(),
        )
        .unwrap_or_else(|error| panic!("logger: {error}"));
        let weak = std::sync::Arc::downgrade(&observability.logger());
        let app = sc_transport::AppName::new(daemon::APP_NAME).expect("app");
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            daemon::composition::run(&config, &app, &observability),
        )
        .await
        .expect("no worker handle exists before the stores closure runs")
        .expect_err("endpoint rejected");
        assert_eq!(
            error.to_string(),
            "RUNTIME.ENDPOINT_FAILED the endpoint could not be resolved: TRANSPORT.INVALID_ENDPOINT: invalid-endpoint: endpoint must start with uds: or tcp: — Use uds:<path> or tcp:<socket-addr>."
        );
        assert!(
            !root.path().join("invalid-endpoint-application.db").exists(),
            "endpoint failure must not open the database"
        );
        assert_eq!(weak.strong_count(), 1, "only owner retains logger handle");
        observability.shutdown().expect("consuming shutdown");
        assert!(weak.upgrade().is_none());
    }

    #[tokio::test]
    async fn lock_loser_does_not_open_database() {
        let app = sc_transport::AppName::new(daemon::APP_NAME).expect("app");
        let mut runtime_config = sc_runtime::DaemonConfig::default();
        runtime_config.endpoint_flag = Some("tcp:127.0.0.1:0".to_owned());
        let holder = sc_runtime::testing::DaemonFixture::start_with(
            sc_runtime::Daemon::builder(&app, &runtime_config)
                .stores(|| async { Ok(()) })
                .routes(|()| utoipa_axum::router::OpenApiRouter::new()),
            || async {},
        )
        .await
        .expect("fixture holds daemon.lock");
        let root = holder.instance_root();
        let mut values: serde_json::Value =
            serde_json::from_str(include_str!("../../../config/default.json"))
                .expect("default config");
        values["instance_root"] = serde_json::json!(root);
        values["database"] = serde_json::json!("losing-invocation-application.db");
        let mut config: daemon::AppConfig = serde_json::from_value(values).expect("config");
        config.daemon.endpoint_flag = Some("tcp:127.0.0.1:0".to_owned());
        let observability = daemon::observability::Observability::init(
            daemon::APP_NAME,
            &config.logging,
            root.to_path_buf(),
        )
        .unwrap_or_else(|error| panic!("logger: {error}"));
        let weak = std::sync::Arc::downgrade(&observability.logger());
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            daemon::composition::run(&config, &app, &observability),
        )
        .await
        .expect("lock contention and unused sender cleanup are bounded")
        .expect_err("lock held");
        assert_eq!(
            error.to_string(),
            "RUNTIME.LOCK_HELD a daemon already holds the instance lock — stop the other daemon for this instance root, or choose a different instance root"
        );
        assert!(
            !root.join("losing-invocation-application.db").exists(),
            "losing invocation must not open its database"
        );
        assert_eq!(weak.strong_count(), 1, "unused startup logger was released");
        observability.shutdown().expect("logger shutdown");
        let health: serde_json::Value = holder
            .client()
            .get("/health")
            .await
            .expect("holder still serves");
        assert_eq!(health["ok"], true);
        holder.shutdown().await.expect("fixture cleanup");
    }

    #[test]
    fn config_startup_uses_each_library_code_once() {
        let errors = [
            ConfigError::MissingDefault {
                path: Path::new("config/default.json").to_path_buf(),
            },
            ConfigError::Read {
                path: Path::new("config/default.json").to_path_buf(),
                source: std::io::Error::other("denied"),
            },
            ConfigError::Parse {
                path: Path::new("config/default.json").to_path_buf(),
                line: 2,
                column: 4,
                message: "unexpected ; token".to_owned(),
            },
            ConfigError::Override {
                variable: "MY_APP__A__B".to_owned(),
            },
            ConfigError::Deserialize {
                message: "type".to_owned(),
                files: vec![Path::new("config/default.json").to_path_buf()],
                variables: vec!["MY_APP__A".to_owned()],
            },
            ConfigError::InvalidName {
                name: "my app".to_owned(),
            },
            ConfigError::NonUnicode {
                variable: OsString::from("MY_APP__NAME"),
            },
        ];
        for err in &errors {
            assert_library_line(err);
        }
    }
}
