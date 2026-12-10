//! Report-only CLI. `daemon start` is the one command that execs the daemon.
//!
//! A missing daemon does not start the daemon. `--json` prints one envelope.
//! `DAEMON.NOT_RUNNING` exits 3.

pub mod bdc;

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One CLI process sends one request.
const REQUEST_ID: &str = "cli-1";

use clap::{Parser, Subcommand};
use sc_command::{Envelope, ErrorKind, OpError};
use sc_transport::{Client, Endpoint, TransportConfig, TransportError};
use serde_json::Value;

/// Process status for [`sc_transport::CODE_DAEMON_NOT_RUNNING`].
const EXIT_DAEMON_NOT_RUNNING: u8 = 3;

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "bd-cache";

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
    /// A command that sends one request and prints the result.
    #[cfg(feature = "cron")]
    Report(ReportCommand),
}

/// One report-only request. `daemon start` is not a variant.
#[cfg(feature = "cron")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportCommand {
    json: bool,
    request: ReportRequest,
}

/// Cron schedule management. Present only when cron was selected at generation.
#[cfg(feature = "cron")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum ReportRequest {
    Cron {
        path: &'static str,
        body: Value,
        endpoint: Option<String>,
    },
}

/// Text and JSON a command writes. Failures use stderr. Successful data and
/// `--json` envelopes use stdout.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandReport {
    /// Process status.
    pub code: ExitCode,
    /// Successful data, or the JSON envelope when `--json` is set.
    pub stdout: String,
    /// `CODE cause — recovery` when the command fails without `--json`.
    pub stderr: String,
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
#[command(name = APP_NAME)]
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
    /// Cron schedule commands.
    #[cfg(feature = "cron")]
    Cron {
        #[command(subcommand)]
        action: CronAction,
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
    /// Add a schedule. `--spec-json` and `--input-json` must be JSON values.
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        cron: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        spec_json: String,
        #[arg(long, default_value_t = 60_000)]
        timeout_ms: u64,
        #[arg(long, default_value = "{}")]
        input_json: String,
    },
    /// List schedules.
    List,
    /// Remove one schedule by id.
    Remove { id: i64 },
    /// Enable one schedule by id.
    Enable { id: i64 },
    /// Disable one schedule by id.
    Disable { id: i64 },
    /// Trigger one schedule by id.
    Trigger { id: i64 },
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
        CliArgs::try_parse_from(std::iter::once(APP_NAME.to_owned()).chain(args.iter().cloned()))
            .map_err(ParseError::from_clap)?;
    let endpoint = parsed.endpoint;
    let json = parsed.json;
    let command = match parsed.command {
        CliCommand::Daemon {
            action: DaemonAction::Start,
        } => Command::DaemonStart { json },
        #[cfg(feature = "cron")]
        CliCommand::Cron { action } => {
            let (path, body) = match action {
                CronAction::Add {
                    name,
                    cron,
                    kind,
                    spec_json,
                    timeout_ms,
                    input_json,
                } => {
                    let spec: Value = serde_json::from_str(&spec_json)
                        .map_err(|_| ParseError::usage("--spec-json must be a JSON value"))?;
                    let input: Value = serde_json::from_str(&input_json)
                        .map_err(|_| ParseError::usage("--input-json must be a JSON value"))?;
                    let timeout = std::time::Duration::from_millis(timeout_ms);
                    (
                        api_types::CRON_ADD_PATH,
                        serde_json::json!({
                            "name": name,
                            "cron": cron,
                            "job": {
                                "kind": kind,
                                "spec": spec,
                                "timeout": {
                                    "secs": timeout.as_secs(),
                                    "nanos": timeout.subsec_nanos()
                                }
                            },
                            "input": input
                        }),
                    )
                }
                CronAction::List => (api_types::CRON_LIST_PATH, serde_json::json!({})),
                CronAction::Remove { id } => {
                    (api_types::CRON_REMOVE_PATH, serde_json::json!({"id": id}))
                }
                CronAction::Enable { id } => {
                    (api_types::CRON_ENABLE_PATH, serde_json::json!({"id": id}))
                }
                CronAction::Disable { id } => {
                    (api_types::CRON_DISABLE_PATH, serde_json::json!({"id": id}))
                }
                CronAction::Trigger { id } => {
                    (api_types::CRON_TRIGGER_PATH, serde_json::json!({"id": id}))
                }
            };
            Command::Report(ReportCommand {
                json,
                request: ReportRequest::Cron {
                    path,
                    body,
                    endpoint,
                },
            })
        }
    };
    Ok(command)
}

/// True when argv asked for the JSON envelope, including usage failures that
/// never become a [`Command`].
#[must_use]
pub fn args_request_json(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--json")
}

/// Writes a parse failure. Help stays plain text. Other failures print the
/// agent line on stderr, and the JSON envelope on stdout when `json` is set.
pub fn write_parse_error(error: &ParseError, json: bool) -> ExitCode {
    if let Some(help) = &error.help {
        print!("{help}");
        return ExitCode::from(error.exit_code);
    }
    eprintln!("{error}");
    if json {
        println!("{}", usage_envelope(error));
    }
    ExitCode::from(error.exit_code)
}

fn usage_envelope(error: &ParseError) -> String {
    let operation = OpError::from_code(ErrorKind::InvalidInput, error.code, error.cause.clone())
        .with_suggestion(error.recovery);
    envelope_json(&Envelope::<Value>::failure(operation))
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
        Some(format!("run {APP_NAME} daemon start"))
    } else {
        None
    };
    OpError::from_transport_strings(code, &endpoint, &cause, action.as_deref())
}

/// Runs a report-only command. `daemon start` is a different type, so this
/// function cannot receive it.
///
/// # Errors
///
/// The returned status is non-zero when the command fails. `--json` puts the
/// envelope on stdout. Without `--json`, failure text is on stderr and
/// successful data is on stdout.
#[cfg(feature = "cron")]
pub async fn execute(command: ReportCommand) -> CommandReport {
    let json = command.json;
    execute_inner(command, post_command)
        .await
        .unwrap_or_else(|error| config_report(&error, json))
}

/// Runs a report-only command and writes its report to the process streams.
#[cfg(feature = "cron")]
pub async fn run(command: ReportCommand) -> ExitCode {
    write_report(&execute(command).await)
}

fn write_report(report: &CommandReport) -> ExitCode {
    if !report.stderr.is_empty() {
        eprintln!("{}", report.stderr);
    }
    if !report.stdout.is_empty() {
        println!("{}", report.stdout);
    }
    report.code
}

fn config_report(error: &sc_config::ConfigError, json: bool) -> CommandReport {
    let stderr = api_types::agent_line(error.code(), error.cause(), error.recovery());
    let stdout = if json {
        let operation = OpError::from_code(ErrorKind::InvalidInput, error.code(), error.cause())
            .with_suggestion(error.recovery());
        envelope_json(&Envelope::<Value>::failure(operation))
    } else {
        String::new()
    };
    CommandReport {
        code: ExitCode::from(1),
        stdout,
        stderr,
    }
}

#[cfg(feature = "cron")]
async fn execute_inner(
    command: ReportCommand,
    post: impl AsyncFnOnce(Option<&str>, &str, &Value, bool) -> Result<Reply, sc_config::ConfigError>,
) -> Result<CommandReport, sc_config::ConfigError> {
    let ReportCommand { json, request } = command;
    let (endpoint_flag, path, body) = match request {
        ReportRequest::Cron {
            path,
            body,
            endpoint,
        } => (endpoint, path, body),
    };
    match post(endpoint_flag.as_deref(), path, &body, json).await? {
        Reply::Value(value) => Ok(project_value(value, json)),
        Reply::Report(report) => Ok(report),
    }
}

fn project_value(value: Value, json: bool) -> CommandReport {
    let failed = value.get("ok").and_then(Value::as_bool) != Some(true);
    if json {
        return CommandReport {
            code: if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            },
            stdout: serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned()),
            stderr: String::new(),
        };
    }
    if failed {
        CommandReport {
            code: ExitCode::from(1),
            stdout: String::new(),
            stderr: plain_failure(&value),
        }
    } else {
        let stdout = match value.get("data") {
            Some(data) if !data.is_null() => serde_json::to_string(data).unwrap_or_default(),
            _ => String::new(),
        };
        CommandReport {
            code: ExitCode::SUCCESS,
            stdout,
            stderr: String::new(),
        }
    }
}

fn plain_failure(value: &Value) -> String {
    let error = value.get("error");
    let code = error
        .and_then(|item| item.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("CLI.REQUEST");
    let cause = error
        .and_then(|item| item.get("message"))
        .and_then(Value::as_str)
        .unwrap_or("the command failed");
    let recovery = error
        .and_then(|item| item.get("suggested_action"))
        .and_then(Value::as_str)
        .unwrap_or("read the daemon error and retry the command");
    api_types::agent_line(code, cause, recovery)
}

fn transport_report(error: &TransportError, json: bool) -> CommandReport {
    let status = if error.code() == sc_transport::CODE_DAEMON_NOT_RUNNING {
        ExitCode::from(EXIT_DAEMON_NOT_RUNNING)
    } else {
        ExitCode::from(1)
    };
    if json {
        let envelope: Envelope<Value> = Envelope::failure(map_transport(error));
        CommandReport {
            code: status,
            stdout: envelope_json(&envelope),
            stderr: String::new(),
        }
    } else {
        CommandReport {
            code: status,
            stdout: String::new(),
            stderr: transport_line(error),
        }
    }
}

fn transport_line(error: &TransportError) -> String {
    let recovery = if error.code() == sc_transport::CODE_DAEMON_NOT_RUNNING {
        format!("run {APP_NAME} daemon start")
    } else {
        error.recovery().to_owned()
    };
    let cause = if error.subject().is_empty() {
        error.detail()
    } else {
        error.fact_text()
    };
    api_types::agent_line(error.code(), cause, &recovery)
}

fn envelope_json(envelope: &Envelope<Value>) -> String {
    serde_json::to_string(envelope).unwrap_or_else(|_| "{}".to_owned())
}

/// Example choice: the daemon binary is `{app}-daemon` beside this executable.
#[must_use]
pub fn daemon_binary() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    Some(parent.join(format!("{APP_NAME}-daemon")))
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
    path: Option<PathBuf>,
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
            path: Some(path.to_path_buf()),
        }
    }

    fn io(path: &Path, error: &std::io::Error) -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: format!("could not exec {}: {error}", path.display()),
            recovery: DAEMON_EXEC_RECOVERY,
            path: Some(path.to_path_buf()),
        }
    }

    #[cfg(not(unix))]
    fn status(path: &Path, status: &std::process::ExitStatus) -> Self {
        Self {
            code: CODE_DAEMON_EXEC,
            cause: format!("daemon binary {} exited {status}", path.display()),
            recovery: DAEMON_EXEC_RECOVERY,
            path: Some(path.to_path_buf()),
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
        envelope_json(&Envelope::<Value>::failure(operation))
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
    let path = error.path.as_ref().map(|path| path.display().to_string());
    OpError::from_code(ErrorKind::Unavailable, error.code, DAEMON_EXEC_MESSAGE)
        .with_details(serde_json::json!({"path": path, "cause": error.cause}))
        .with_suggestion(error.recovery)
}

enum Reply {
    Value(Value),
    Report(CommandReport),
}

async fn post_command(
    endpoint_flag: Option<&str>,
    path: &str,
    body: &Value,
    json: bool,
) -> Result<Reply, sc_config::ConfigError> {
    let result = async {
        let endpoint = resolve(endpoint_flag)?;
        let client = Client::new(endpoint)?.with_header("x-request-id", correlation_id())?;
        client
            .post(path, body)
            .await
            .map_err(RequestError::Transport)
    }
    .await;
    match result {
        Ok(value) => Ok(Reply::Value(value)),
        Err(RequestError::Transport(error)) => Ok(Reply::Report(transport_report(&error, json))),
        Err(RequestError::Config(error)) => Err(error),
    }
}

fn correlation_id() -> &'static str {
    REQUEST_ID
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
    load_named_transport(APP_NAME)
}

fn load_named_transport(name: &str) -> Result<TransportConfig, sc_config::ConfigError> {
    let config_name = sc_config::AppName::new(name)?;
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
    use serde_json::json;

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
    fn widget_commands_are_absent() {
        let widget = parse(&[
            "widget".into(),
            "get".into(),
            "--id".into(),
            "widget-1".into(),
        ]);
        assert!(widget.is_err(), "widget command is still registered");
        let row = parse(&[
            "delete".into(),
            "row".into(),
            "widgets".into(),
            "widget-1".into(),
        ]);
        assert!(row.is_err(), "delete row command is still registered");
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

    #[test]
    fn one_process_uses_one_request_id() {
        assert_eq!(correlation_id(), REQUEST_ID);
        assert_eq!(correlation_id(), correlation_id());
    }

    #[test]
    fn invalid_app_name_is_not_a_default_transport() {
        let error = load_named_transport("bad name").expect_err("name");
        assert_eq!(error.code(), "APP.INVALID_NAME");
    }

    #[test]
    fn json_usage_failure_emits_an_envelope() {
        let error = parse(&["--json".into(), "--nope".into()]).expect_err("usage");
        let body: Value = serde_json::from_str(&usage_envelope(&error)).expect("envelope");
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["code"], CODE_USAGE);
        assert!(body["error"]["suggested_action"].is_string());
        assert!(error.to_string().starts_with("CLI.USAGE "));
    }

    #[test]
    fn plain_results_split_stderr_and_stdout() {
        let ok = project_value(json!({"ok": true, "data": {"id": 7}, "error": null}), false);
        assert_eq!(ok.stdout, r#"{"id":7}"#);
        assert!(ok.stderr.is_empty());
        assert_eq!(ok.code, ExitCode::SUCCESS);

        let bad = project_value(
            json!({
                "ok": false,
                "data": null,
                "error": {
                    "code": "CRON.NOT_FOUND",
                    "message": "missing",
                    "suggested_action": "list schedules"
                }
            }),
            false,
        );
        assert!(bad.stdout.is_empty());
        assert_eq!(bad.stderr, "CRON.NOT_FOUND missing — list schedules");

        let transport = "not-an-endpoint".parse::<Endpoint>().expect_err("endpoint");
        let plain = transport_report(&transport, false);
        assert!(plain.stdout.is_empty());
        assert!(plain.stderr.starts_with("TRANSPORT.INVALID_ENDPOINT "));
        assert!(plain.stderr.contains('—'));
        let json = transport_report(&transport, true);
        assert!(json.stderr.is_empty());
        let body: Value = serde_json::from_str(&json.stdout).expect("envelope");
        assert_eq!(body["error"]["code"], "TRANSPORT.INVALID_ENDPOINT");
    }
}
