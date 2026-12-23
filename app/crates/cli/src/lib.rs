//! Report-only CLI. `daemon start` is the one command that execs the daemon.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

use clap::{CommandFactory, Parser, Subcommand};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_transport::{Client, Endpoint, TransportConfig, TransportError};
use serde_json::Value;

mod cache;

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "beads-cache";

/// Public executable and command-line name.
pub const CLI_NAME: &str = "bdc";

/// Stable code for argv that does not match a command.
pub const CODE_USAGE: &str = "CLI.USAGE";

/// Stable code when `daemon start` cannot exec the sibling daemon binary.
pub const CODE_DAEMON_EXEC: &str = "DAEMON.EXEC_FAILED";

/// Recovery line for [`CODE_DAEMON_EXEC`].
const DAEMON_EXEC_RECOVERY: &str = "build the sibling daemon binary and run daemon start again";

/// Envelope message for [`CODE_DAEMON_EXEC`].
const DAEMON_EXEC_MESSAGE: &str = "the daemon binary could not be started";

/// Parsed argv, excluding the program name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Exec the daemon binary. Report-only commands never produce this.
    DaemonStart {
        /// `--json` was present.
        json: bool,
    },
    /// A report-only operation.
    Op(Operation),
}

/// An HTTP operation prepared from its typed command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    path: String,
    body: Value,
    endpoint: Option<String>,
    json: bool,
}

/// Structured parse failure. `--help` carries clap's rendered text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Stable code. Usage failures use [`CODE_USAGE`].
    pub code: &'static str,
    /// What was wrong with the arguments.
    pub cause: String,
    /// How to recover.
    pub recovery: &'static str,
    /// Process status. Help exits 0. Usage exits 2.
    pub exit_code: u8,
    /// Rendered help or version text, when clap asked to display it.
    pub help: Option<String>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&api_types::agent_line(
            self.code,
            &self.cause,
            self.recovery,
        ))
    }
}

impl ParseError {
    /// The request validation envelope for `--json`. Usage and help remain text.
    #[must_use]
    pub fn input_envelope(&self) -> Option<Envelope<Value>> {
        (self.code == sc_command::CODE_INPUT_INVALID)
            .then(|| Envelope::failure(api_types::input_error(&self.cause)))
    }

    fn usage(cause: impl Into<String>) -> Self {
        Self {
            code: CODE_USAGE,
            cause: cause.into(),
            recovery: "run with --help",
            exit_code: 2,
            help: None,
        }
    }

    fn from_clap(err: clap::Error) -> Self {
        let help = matches!(
            err.kind(),
            clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
        );
        if help {
            let exit_code = u8::try_from(err.exit_code()).unwrap_or(0);
            return Self {
                code: CODE_USAGE,
                cause: "help requested".to_owned(),
                recovery: "see the command help",
                exit_code,
                help: Some(err.to_string()),
            };
        }
        if err.kind() == clap::error::ErrorKind::ValueValidation {
            let cause = std::error::Error::source(&err)
                .map(ToString::to_string)
                .unwrap_or_else(|| err.to_string());
            return Self {
                code: sc_command::CODE_INPUT_INVALID,
                ..Self::usage(cause)
            };
        }
        let cause = err
            .to_string()
            .lines()
            .find(|line| !line.is_empty())
            .unwrap_or("invalid arguments")
            .to_owned();
        Self::usage(cause)
    }
}

#[derive(Parser, Debug)]
#[command(name = CLI_NAME)]
struct CliArgs {
    /// Endpoint override (`uds:<path>` or `tcp:<socket-addr>`).
    #[arg(long, global = true)]
    endpoint: Option<String>,

    /// Print the JSON envelope.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// Daemon process commands.
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
    /// Cache administration commands.
    #[command(name = segment(api_types::CACHE_SCOPES_LIST,0))]
    Cache {
        #[command(subcommand)]
        action: cache::CacheAction,
    },
}

#[derive(Subcommand, Debug)]
enum DaemonAction {
    /// Replace this process with the daemon binary.
    Start,
}

#[cfg(feature = "cron")]
#[derive(Subcommand, Debug)]
enum CronAction {
    /// Add a schedule.
    #[command(name = word(api_types::CRON_ADD, false))]
    Add(Box<api_types::CronAdd>),
    /// List schedules.
    #[command(name = word(api_types::CRON_LIST, false))]
    List(api_types::CronList),
    /// Remove one schedule by id.
    #[command(name = word(api_types::CRON_REMOVE, false))]
    Remove(api_types::CronId),
    /// Enable one schedule by id.
    #[command(name = word(api_types::CRON_ENABLE, false))]
    Enable(api_types::CronId),
    /// Disable one schedule by id.
    #[command(name = word(api_types::CRON_DISABLE, false))]
    Disable(api_types::CronId),
    /// Trigger one schedule by id.
    #[command(name = word(api_types::CRON_TRIGGER, false))]
    Trigger(api_types::CronId),
}

fn word(name: sc_command::OpName, group: bool) -> &'static str {
    let name = name.as_str();
    name.split_once('.')
        .map_or(name, |(first, rest)| if group { first } else { rest })
}

fn segment(name: sc_command::OpName, index: usize) -> &'static str {
    name.as_str().split('.').nth(index).unwrap_or(name.as_str())
}

/// Builds the CLI command tree without parsing process arguments.
#[must_use]
pub fn command() -> clap::Command {
    CliArgs::command()
}

/// Loads the endpoint fields and ignores the daemon-only keys.
#[derive(Debug, serde::Deserialize)]
struct CliConfig {
    #[serde(flatten)]
    transport: TransportConfig,
}

/// Parses CLI arguments.
///
/// # Errors
///
/// Returns [`ParseError`] with code [`CODE_USAGE`] when the arguments do not
/// match a command.
pub fn parse(args: &[String]) -> Result<Command, ParseError> {
    let parsed =
        CliArgs::try_parse_from(std::iter::once(CLI_NAME.to_owned()).chain(args.iter().cloned()))
            .map_err(ParseError::from_clap)?;
    let (op, body) = match parsed.command {
        CliCommand::Daemon {
            action: DaemonAction::Start,
        } => {
            return Ok(Command::DaemonStart { json: parsed.json });
        }
        CliCommand::Cache { action } => action.operation()?,
    };
    Ok(Command::Op(Operation {
        path: sc_command::op_path(op.as_str())
            .ok_or_else(|| ParseError::usage("invalid operation name"))?,
        body,
        endpoint: parsed.endpoint,
        json: parsed.json,
    }))
}

/// Maps one transport failure into the CLI envelope error.
///
/// `DAEMON.NOT_RUNNING` uses `run <app> daemon start` from this application's
/// name. Transport does not carry that string. This mapping has no operation
/// context.
#[must_use]
pub fn map_transport(error: &TransportError) -> OpError {
    let code = error.code();
    let (endpoint, cause) = (error.subject(), error.detail());
    let action = if code == sc_transport::CODE_DAEMON_NOT_RUNNING {
        Some(format!("run {CLI_NAME} daemon start"))
    } else {
        None
    };
    OpError::from_transport_strings(code, &endpoint, &cause, action.as_deref())
}

/// Runs a report-only operation.
///
/// # Errors
///
/// The returned status is non-zero when the command fails. The string is the
/// JSON envelope when `--json` is set.
pub async fn execute(operation: Operation) -> (ExitCode, String) {
    execute_inner(operation, post_operation)
        .await
        .unwrap_or_else(|error| (ExitCode::from(1), config_error(&error)))
}

/// Runs a report-only command, printing configuration failures to stderr.
pub async fn run(operation: Operation) -> ExitCode {
    match execute_inner(operation, post_operation).await {
        Ok((code, text)) => {
            if !text.is_empty() {
                println!("{text}");
            }
            code
        }
        Err(error) => {
            eprintln!("{}", config_error(&error));
            ExitCode::from(1)
        }
    }
}

fn config_error(error: &sc_config::ConfigError) -> String {
    api_types::agent_line(error.code(), error.cause(), error.recovery())
}

async fn execute_inner(
    Operation {
        path,
        body,
        endpoint,
        json,
    }: Operation,
    post: impl AsyncFnOnce(Option<&str>, &str, &Value, bool) -> Result<Reply, sc_config::ConfigError>,
) -> Result<(ExitCode, String), sc_config::ConfigError> {
    match post(endpoint.as_deref(), &path, &body, json).await? {
        Reply::Value(value) => {
            let failed = value.get("ok").and_then(Value::as_bool) != Some(true);
            let text = if json {
                serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned())
            } else {
                String::new()
            };
            let code = if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            };
            Ok((code, text))
        }
        Reply::Report(code, text) => Ok((code, text)),
    }
}

fn transport_report(error: &TransportError, json: bool) -> (ExitCode, String) {
    let text = if json {
        let envelope: Envelope<Value> = Envelope::failure(map_transport(error));
        serde_json::to_string(&envelope).unwrap_or_else(|_| "{}".to_owned())
    } else {
        error.to_string()
    };
    (ExitCode::from(1), text)
}

/// Locates the sibling daemon executable.
#[must_use]
pub fn daemon_binary() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    Some(parent.join(format!("daemon{}", std::env::consts::EXE_SUFFIX)))
}

/// Text a failed `daemon start` writes. Stdout is empty unless `--json` is set.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonStartReport {
    /// Process status. Failed exec is 1. A Windows wait that exits 0 is 0.
    pub code: ExitCode,
    /// Coded stderr line, without a trailing newline.
    pub stderr: String,
    /// JSON envelope when `--json` is set. Empty otherwise.
    pub stdout: String,
}

/// Replaces this process with the daemon binary.
///
/// A missing sibling binary, or any exec that returns, sets
/// [`DaemonStartReport::stderr`] to a [`CODE_DAEMON_EXEC`] line. `json` also
/// fills [`DaemonStartReport::stdout`] with the failure envelope
/// `{version, ok, data, error}`. The caller writes those strings.
pub fn exec_daemon(json: bool) -> DaemonStartReport {
    let path = match prepare_daemon_path() {
        Ok(path) => path,
        Err(error) => return error.report(json),
    };
    let mut command = std::process::Command::new(&path);
    #[cfg(unix)]
    {
        #[cfg(unix)]
        use std::os::unix::process::CommandExt;
        let io_error = command.exec();
        DaemonExecError::io(&path, &io_error).report(json)
    }
    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(status) if status.success() => DaemonStartReport {
                code: ExitCode::SUCCESS,
                stderr: String::new(),
                stdout: String::new(),
            },
            Ok(status) => DaemonExecError::status(&path, &status).report(json),
            Err(error) => DaemonExecError::io(&path, &error).report(json),
        }
    }
}

/// Coded failure when `daemon start` does not replace this process.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DaemonExecError {
    code: &'static str,
    cause: String,
    recovery: &'static str,
    path: Option<String>,
}

impl fmt::Display for DaemonExecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&api_types::agent_line(
            self.code,
            &self.cause,
            self.recovery,
        ))
    }
}

impl DaemonExecError {
    fn unresolved() -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: "could not locate this executable or its directory".to_owned(),
            recovery: DAEMON_EXEC_RECOVERY,
            path: None,
        }
    }

    fn missing(path: &Path) -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: format!("daemon binary {} is missing", path.display()),
            recovery: DAEMON_EXEC_RECOVERY,
            path: Some(path.display().to_string()),
        }
    }

    fn io(path: &Path, error: &std::io::Error) -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: format!("could not exec {}: {error}", path.display()),
            recovery: DAEMON_EXEC_RECOVERY,
            path: Some(path.display().to_string()),
        }
    }

    #[cfg(not(unix))]
    fn status(path: &Path, status: &std::process::ExitStatus) -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: format!("daemon binary {} exited {status}", path.display()),
            recovery: DAEMON_EXEC_RECOVERY,
            path: Some(path.display().to_string()),
        }
    }

    fn report(&self, json: bool) -> DaemonStartReport {
        let stderr = self.to_string();
        let stdout = if json {
            self.envelope_json()
        } else {
            String::new()
        };
        DaemonStartReport {
            code: ExitCode::from(1),
            stderr,
            stdout,
        }
    }

    fn envelope_json(&self) -> String {
        let operation = exec_operation(self);
        let envelope: Envelope<Value> = Envelope::failure(operation);
        serde_json::to_string(&envelope).unwrap_or_else(|_| "{}".to_owned())
    }
}

fn prepare_daemon_path() -> Result<PathBuf, DaemonExecError> {
    let Some(path) = daemon_binary() else {
        return Err(DaemonExecError::unresolved());
    };
    if path.is_file() {
        Ok(path)
    } else {
        Err(DaemonExecError::missing(&path))
    }
}

fn exec_operation(error: &DaemonExecError) -> OpError {
    OpError::from_code(ErrorKind::Unavailable, error.code, DAEMON_EXEC_MESSAGE)
        .with_details(serde_json::json!({"path": error.path, "cause": error.cause}))
        .with_suggestion(error.recovery)
}

enum Reply {
    Value(Value),
    Report(ExitCode, String),
}

async fn post_operation(
    endpoint_flag: Option<&str>,
    path: &str,
    body: &Value,
    json: bool,
) -> Result<Reply, sc_config::ConfigError> {
    let result = async {
        let endpoint = resolve(endpoint_flag)?;
        let client = Client::new(endpoint)?.with_header("x-request-id", &correlation_id())?;
        client
            .post(path, body)
            .await
            .map_err(RequestError::Transport)
    }
    .await;
    match result {
        Ok(value) => Ok(Reply::Value(value)),
        Err(RequestError::Transport(error)) => {
            let (code, text) = transport_report(&error, json);
            Ok(Reply::Report(code, text))
        }
        Err(RequestError::Config(error)) => Err(error),
    }
}

fn correlation_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let tick = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("cli-{tick}")
}

enum RequestError {
    Transport(TransportError),
    Config(sc_config::ConfigError),
}

impl From<TransportError> for RequestError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

fn resolve(endpoint_flag: Option<&str>) -> Result<Endpoint, RequestError> {
    let app = sc_transport::AppName::new(APP_NAME)?;
    let transport = load_transport().map_err(RequestError::Config)?;
    let flag = endpoint_flag.map(OsStr::new);
    sc_transport::resolve_endpoint_from_env(&app, flag, &transport).map_err(RequestError::Transport)
}

fn load_transport() -> Result<TransportConfig, sc_config::ConfigError> {
    let Ok(config_name) = sc_config::AppName::new(APP_NAME) else {
        return Ok(TransportConfig::default());
    };
    match sc_config::load::<CliConfig>(config_name) {
        Ok(config) => Ok(config.transport),
        Err(sc_config::ConfigError::MissingDefault { .. }) => Ok(TransportConfig::default()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "../tests/support/report_only.rs"]
mod report_only_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_flag_uses_the_usage_code() {
        let err = parse(&["--nope".into()]).expect_err("flag");
        assert_eq!(err.code, CODE_USAGE);
        assert_eq!(err.exit_code, 2);
        let text = err.to_string();
        assert!(text.starts_with("CLI.USAGE "));
        assert!(text.contains('—'));
    }

    #[test]
    fn daemon_start_records_json() {
        let plain = parse(&["daemon".into(), "start".into()]).expect("parse");
        assert_eq!(plain, Command::DaemonStart { json: false });
        let json = parse(&["--json".into(), "daemon".into(), "start".into()]).expect("json");
        assert_eq!(json, Command::DaemonStart { json: true });
    }

    #[test]
    fn missing_sibling_daemon_is_coded() {
        let path = PathBuf::from(format!("{APP_NAME}-daemon"));
        let error = DaemonExecError::missing(&path);
        let report = error.report(true);
        assert_eq!(report.code, ExitCode::from(1));
        assert!(report.stderr.starts_with(&format!("{CODE_DAEMON_EXEC} ")));
        assert!(report.stderr.contains('—'));
        assert!(report.stderr.contains(DAEMON_EXEC_RECOVERY));
        assert!(report.stderr.contains(&path.display().to_string()));
        let body: Value = serde_json::from_str(&report.stdout).expect("envelope");
        assert_eq!(body["ok"], false);
        assert!(body["data"].is_null());
        assert_eq!(body["version"], "1");
        assert_eq!(body["error"]["code"], CODE_DAEMON_EXEC);
        assert_eq!(body["error"]["kind"], "unavailable");
        assert_eq!(body["error"]["message"], DAEMON_EXEC_MESSAGE);
        assert_eq!(body["error"]["suggested_action"], DAEMON_EXEC_RECOVERY);
        assert_eq!(body["error"]["details"]["path"], path.display().to_string());
        let plain = DaemonExecError::missing(&path).report(false);
        assert!(plain.stdout.is_empty());
        assert_eq!(plain.stderr, report.stderr);
    }

    #[test]
    fn unresolved_daemon_path_has_null_path() {
        let report = DaemonExecError::unresolved().report(true);
        let body: Value = serde_json::from_str(&report.stdout).expect("envelope");
        assert!(body["error"]["details"]["path"].is_null());
        assert!(report.stderr.contains("could not locate this executable"));
    }

    #[test]
    fn this_process_has_no_sibling_daemon() {
        let error = prepare_daemon_path().expect_err("sibling daemon");
        assert_eq!(error.code, CODE_DAEMON_EXEC);
        assert!(error.cause.contains("is missing"));
    }

    #[test]
    fn exec_io_error_names_the_path() {
        let path = PathBuf::from("missing-daemon");
        let io_error =
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "permission denied");
        let report = DaemonExecError::io(&path, &io_error).report(false);
        assert!(report.stderr.contains("permission denied"));
        assert!(report.stderr.contains("missing-daemon"));
        assert!(report.stdout.is_empty());
    }
}

#[cfg(test)]
mod operation_tests {
    use super::*;

    #[test]
    fn every_name_constant_has_a_command() {
        let command = command();
        assert_eq!(command.get_name(), "bdc");
        assert_eq!(APP_NAME, daemon::APP_NAME);
        let roots: std::collections::BTreeSet<_> = command
            .get_subcommands()
            .map(clap::Command::get_name)
            .collect();
        assert_eq!(roots, ["cache", "daemon"].into_iter().collect());
        for op in api_types::ADMIN_OPS {
            let mut node = &command;
            for segment in op.as_str().split('.') {
                node = node
                    .find_subcommand(segment)
                    .expect("typed op has CLI command");
            }
            assert_eq!(node.get_subcommands().count(), 0);
        }
        #[cfg(feature = "cron")]
        assert!(
            command
                .find_subcommand("cache")
                .unwrap()
                .find_subcommand("cron")
                .is_some()
        );
    }

    #[cfg(feature = "cron")]
    #[test]
    fn cron_add_parses_json_flags() {
        let args = [
            "cache",
            "cron",
            "add",
            "--name",
            "test",
            "--cron",
            "0 * * * * *",
            "--kind",
            "monty",
            "--spec-json",
            r#"{"source":"[]"}"#,
        ];
        let parsed = parse(&args.map(String::from)).expect("cron command");
        let Command::Op(Operation { path, body, .. }) = parsed else {
            panic!("expected cron command")
        };
        assert_eq!(
            path,
            sc_command::op_path(api_types::CRON_ADD.as_str()).unwrap()
        );
        assert_eq!(body["job"]["spec"], serde_json::json!({"source": "[]"}));
        assert_eq!(
            body["job"]["timeout"],
            serde_json::json!({"secs": 60, "nanos": 0})
        );
        assert_eq!(body["input"], serde_json::json!({}));
    }

    #[test]
    fn cache_commands_produce_registered_typed_requests() {
        for (args, op) in [
            (
                vec!["cache", "scopes", "list", "--db", "p"],
                api_types::CACHE_SCOPES_LIST,
            ),
            (
                vec![
                    "cache", "scopes", "add", "--db", "p", "--name", "work", "--label", "x",
                ],
                api_types::CACHE_SCOPES_ADD,
            ),
            (
                vec!["cache", "scopes", "remove", "--db", "p", "--name", "work"],
                api_types::CACHE_SCOPES_REMOVE,
            ),
            (
                vec!["cache", "sync", "run", "--db", "p"],
                api_types::CACHE_SYNC_RUN,
            ),
            (
                vec![
                    "cache", "outbox", "list", "--db", "p", "--state", "resolved",
                ],
                api_types::CACHE_OUTBOX_LIST,
            ),
            (
                vec!["cache", "conflicts", "list", "--db", "p"],
                api_types::CACHE_CONFLICTS_LIST,
            ),
            (
                vec!["cache", "conflicts", "show", "--db", "p", "--id", "2"],
                api_types::CACHE_CONFLICTS_SHOW,
            ),
            (
                vec![
                    "cache",
                    "conflicts",
                    "resolve",
                    "--db",
                    "p",
                    "--id",
                    "2",
                    "--keep",
                    "ours",
                ],
                api_types::CACHE_CONFLICTS_RESOLVE,
            ),
        ] {
            let parsed = parse(&args.into_iter().map(str::to_owned).collect::<Vec<_>>()).unwrap();
            let Command::Op(request) = parsed else {
                panic!("expected operation")
            };
            assert_eq!(request.path, sc_command::op_path(op.as_str()).unwrap());
            assert_eq!(request.body["db"], "p");
            assert!(request.body.get("row_file").is_none());
        }
    }

    #[test]
    fn merged_row_is_loaded_by_cli_and_only_json_goes_to_daemon() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("row.json");
        std::fs::write(&path, r#"{"id":"p-a","title":"merged"}"#).unwrap();
        let args = [
            "cache",
            "conflicts",
            "resolve",
            "--db",
            "p",
            "--id",
            "2",
            "--keep",
            "merged",
            "--row-file",
            path.to_str().unwrap(),
        ];
        let Command::Op(request) = parse(&args.map(str::to_owned)).unwrap() else {
            panic!("expected operation")
        };
        assert_eq!(
            request.body["merged"],
            serde_json::json!({"id":"p-a","title":"merged"})
        );
        assert!(request.body.get("row_file").is_none());
        assert!(
            parse(
                &[
                    "cache",
                    "conflicts",
                    "resolve",
                    "--db",
                    "p",
                    "--id",
                    "2",
                    "--keep",
                    "merged"
                ]
                .map(str::to_owned)
            )
            .is_err()
        );
    }
}
