//! Types shared by the generated daemon and CLI.
//!
//! Cron path constants are the scaffold schedule routes. The widget example
//! types are not part of this application.

use std::fmt;

/// HTTP path for adding a cron schedule.
pub const CRON_ADD_PATH: &str = "/ops/cron.add";
/// HTTP path for listing cron schedules.
pub const CRON_LIST_PATH: &str = "/ops/cron.list";
/// HTTP path for removing a cron schedule.
pub const CRON_REMOVE_PATH: &str = "/ops/cron.remove";
/// HTTP path for enabling a cron schedule.
pub const CRON_ENABLE_PATH: &str = "/ops/cron.enable";
/// HTTP path for disabling a cron schedule.
pub const CRON_DISABLE_PATH: &str = "/ops/cron.disable";
/// HTTP path for manually triggering a cron schedule.
pub const CRON_TRIGGER_PATH: &str = "/ops/cron.trigger";

/// Formats a stable code, cause, and recovery for an agent-facing error.
#[must_use]
pub fn agent_line(code: &str, cause: impl fmt::Display, recovery: &str) -> String {
    format!("{code} {cause} — {recovery}")
}
