//! Operation documents shared by the service and its adapters.

use std::fmt;

mod cache;
pub use cache::{
    ADMIN_OPS, CACHE_CONFLICTS_LIST, CACHE_CONFLICTS_RESOLVE, CACHE_CONFLICTS_SHOW,
    CACHE_OUTBOX_LIST, CACHE_SCOPES_ADD, CACHE_SCOPES_LIST, CACHE_SCOPES_REMOVE, CACHE_SYNC_RUN,
    CacheOutput, ConflictRef, ConflictResolve, DbArg, Keep, OutboxList, OutboxState, ScopeAdd,
    ScopeRef, SyncRun,
};

mod cron;
pub use cron::{
    CronAdd, CronId, CronInvokeError, CronJob, CronList, CronOutput, CronSchedule, CronScheduleId,
    CronTimeout,
};

/// Name of the `cron.add` operation.
pub const CRON_ADD: sc_command::OpName = sc_command::OpName::new("cron.add").unwrap();

/// Name of the `cron.list` operation.
pub const CRON_LIST: sc_command::OpName = sc_command::OpName::new("cron.list").unwrap();

/// Name of the `cron.remove` operation.
pub const CRON_REMOVE: sc_command::OpName = sc_command::OpName::new("cron.remove").unwrap();

/// Name of the `cron.enable` operation.
pub const CRON_ENABLE: sc_command::OpName = sc_command::OpName::new("cron.enable").unwrap();

/// Name of the `cron.disable` operation.
pub const CRON_DISABLE: sc_command::OpName = sc_command::OpName::new("cron.disable").unwrap();

/// Name of the `cron.trigger` operation.
pub const CRON_TRIGGER: sc_command::OpName = sc_command::OpName::new("cron.trigger").unwrap();

/// Encodes a request validation failure with the common input error code.
pub fn input_error(cause: &str) -> sc_command::OpError {
    sc_command::OpError::from_code(
        sc_command::ErrorKind::InvalidInput,
        sc_command::CODE_INPUT_INVALID,
        cause,
    )
}

/// Formats a stable code, cause, and recovery for an agent-facing error.
#[must_use]
pub fn agent_line(code: &str, cause: impl fmt::Display, recovery: &str) -> String {
    format!("{code} {cause} — {recovery}")
}

#[cfg(all(test, feature = "cli", feature = "schema"))]
mod description_tests {
    use clap::Args;
    use serde::{Deserialize, Serialize};
    use utoipa::PartialSchema;

    #[derive(Serialize, Deserialize, schemars::JsonSchema, utoipa::ToSchema, Args)]
    struct Probe {
        /// Visible on all surfaces.
        #[arg(long)]
        shared: String,
        /// Visible in the published schemas.
        #[arg(skip)]
        cli_hidden: String,
        /// Visible only in CLI help.
        #[serde(skip)]
        #[schemars(skip)]
        #[arg(long)]
        internal: String,
    }

    #[test]
    fn skipped_field_is_absent_from_each_surface() {
        let help = Probe::augment_args(clap::Command::new("probe"))
            .render_long_help()
            .to_string();
        assert!(help.contains("--shared"));
        assert!(help.contains("--internal"));
        assert!(!help.contains("cli-hidden"));
        for schema in [
            schemars::schema_for!(Probe).to_value(),
            serde_json::to_value(Probe::schema()).unwrap(),
        ] {
            assert!(schema["properties"].get("shared").is_some());
            assert!(schema["properties"].get("cli_hidden").is_some());
            assert!(schema["properties"].get("internal").is_none());
        }
    }
}
