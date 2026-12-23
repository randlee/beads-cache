//! Typed cache administration documents shared by CLI, HTTP and MCP.

use sc_command::OpName;
use serde::{Deserialize, Serialize};

/// Response document supplied by the cache administration service.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
pub struct CacheOutput(pub serde_json::Value);

macro_rules! names {
    ($($name:ident => $value:literal),+ $(,)?) => {
        $(#[doc = concat!("The `", $value, "` operation.")]
        pub const $name: OpName = OpName::new($value).unwrap();)+
        /// Every cache operation, in registration order.
        pub const ADMIN_OPS: &[OpName] = &[$($name),+];
    };
}
names! {
    CACHE_SCOPES_LIST => "cache.scopes.list",
    CACHE_SCOPES_ADD => "cache.scopes.add",
    CACHE_SCOPES_REMOVE => "cache.scopes.remove",
    CACHE_SYNC_RUN => "cache.sync.run",
    CACHE_OUTBOX_LIST => "cache.outbox.list",
    CACHE_CONFLICTS_LIST => "cache.conflicts.list",
    CACHE_CONFLICTS_SHOW => "cache.conflicts.show",
    CACHE_CONFLICTS_RESOLVE => "cache.conflicts.resolve",
}

/// Selects a database.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct DbArg {
    /// Configured database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
}

/// Adds a named scope filter.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ScopeAdd {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Scope name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub name: String,
    /// Labels all members must carry.
    #[serde(default)]
    #[cfg_attr(feature = "cli", arg(long = "label"))]
    pub labels_all: Vec<String>,
    /// Labels of which a member must carry at least one.
    #[serde(default)]
    #[cfg_attr(feature = "cli", arg(long = "label-any"))]
    pub labels_any: Vec<String>,
    /// Required issue type.
    #[cfg_attr(feature = "cli", arg(long = "type"))]
    pub issue_type: Option<String>,
    /// Required assignee.
    #[cfg_attr(feature = "cli", arg(long))]
    pub assignee: Option<String>,
}

/// Identifies a configured scope.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ScopeRef {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Scope name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub name: String,
}

/// Runs a pull for one or all scopes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct SyncRun {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Scope name, or all scopes when absent.
    #[cfg_attr(feature = "cli", arg(long))]
    pub scope: Option<String>,
}

/// Outbox state visible to an administrator.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
pub enum OutboxState {
    /// Awaiting delivery.
    Pending,
    /// Awaiting conflict resolution.
    Conflict,
    /// Permanently refused.
    Refused,
    /// Resolution completed.
    Resolved,
}

/// Lists a database's retained outbox entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct OutboxList {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Optional state filter.
    #[cfg_attr(feature = "cli", arg(long))]
    pub state: Option<OutboxState>,
}

/// Identifies one conflict in a database.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ConflictRef {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Conflict sequence.
    #[cfg_attr(feature = "cli", arg(long))]
    pub id: i64,
}

/// Version chosen during conflict resolution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
pub enum Keep {
    /// Keep the local version.
    Ours,
    /// Keep bd's version.
    Theirs,
    /// Supply a merged row.
    Merged,
}

/// Resolves a conflict with a selected version.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, utoipa::ToSchema))]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ConflictResolve {
    /// Database name.
    #[cfg_attr(feature = "cli", arg(long))]
    pub db: String,
    /// Conflict sequence.
    #[cfg_attr(feature = "cli", arg(long))]
    pub id: i64,
    /// Which version to retain.
    #[cfg_attr(feature = "cli", arg(long))]
    pub keep: Keep,
    /// Local CLI input; never serialized or included in schemas.
    #[serde(skip)]
    #[cfg_attr(feature = "cli", arg(long, required_if_eq("keep", "merged")))]
    pub row_file: Option<std::path::PathBuf>,
    /// Parsed row supplied to the daemon, which never opens client paths.
    #[cfg_attr(feature = "cli", arg(skip))]
    pub merged: Option<serde_json::Value>,
}
