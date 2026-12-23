//! Cache command hierarchy and conversion to typed operation documents.

use super::ParseError;
use clap::Subcommand;
use serde_json::Value;

#[derive(Debug, Subcommand)]
pub(super) enum CacheAction {
    /// Manage configured scope filters.
    #[command(name = super::segment(api_types::CACHE_SCOPES_LIST,1))]
    Scopes {
        #[command(subcommand)]
        action: Scopes,
    },
    /// Pull configured scopes.
    #[command(name = super::segment(api_types::CACHE_SYNC_RUN,1))]
    Sync {
        #[command(subcommand)]
        action: Sync,
    },
    /// Inspect durable queued writes.
    #[command(name = super::segment(api_types::CACHE_OUTBOX_LIST,1))]
    Outbox {
        #[command(subcommand)]
        action: Outbox,
    },
    /// Inspect and resolve retained conflicts.
    #[command(name = super::segment(api_types::CACHE_CONFLICTS_LIST,1))]
    Conflicts {
        #[command(subcommand)]
        action: Conflicts,
    },
    /// Manage scheduled jobs.
    #[cfg(feature = "cron")]
    Cron {
        #[command(subcommand)]
        action: super::CronAction,
    },
}

#[derive(Debug, Subcommand)]
pub(super) enum Scopes {
    /// List scopes.
    #[command(name = super::segment(api_types::CACHE_SCOPES_LIST,2))]
    List(api_types::DbArg),
    /// Add a scope.
    #[command(name = super::segment(api_types::CACHE_SCOPES_ADD,2))]
    Add(api_types::ScopeAdd),
    /// Remove a scope.
    #[command(name = super::segment(api_types::CACHE_SCOPES_REMOVE,2))]
    Remove(api_types::ScopeRef),
}

#[derive(Debug, Subcommand)]
pub(super) enum Sync {
    /// Run a pull.
    #[command(name = super::segment(api_types::CACHE_SYNC_RUN,2))]
    Run(api_types::SyncRun),
}

#[derive(Debug, Subcommand)]
pub(super) enum Outbox {
    /// List queued writes.
    #[command(name = super::segment(api_types::CACHE_OUTBOX_LIST,2))]
    List(api_types::OutboxList),
}

#[derive(Debug, Subcommand)]
pub(super) enum Conflicts {
    /// List open conflicts.
    #[command(name = super::segment(api_types::CACHE_CONFLICTS_LIST,2))]
    List(api_types::DbArg),
    /// Show one conflict.
    #[command(name = super::segment(api_types::CACHE_CONFLICTS_SHOW,2))]
    Show(api_types::ConflictRef),
    /// Resolve one conflict.
    #[command(name = super::segment(api_types::CACHE_CONFLICTS_RESOLVE,2))]
    Resolve(api_types::ConflictResolve),
}

impl CacheAction {
    pub(super) fn operation(self) -> Result<(sc_command::OpName, Value), ParseError> {
        use api_types::*;
        let (op, body) = match self {
            Self::Scopes {
                action: Scopes::List(req),
            } => (CACHE_SCOPES_LIST, serde_json::to_value(req)),
            Self::Scopes {
                action: Scopes::Add(req),
            } => (CACHE_SCOPES_ADD, serde_json::to_value(req)),
            Self::Scopes {
                action: Scopes::Remove(req),
            } => (CACHE_SCOPES_REMOVE, serde_json::to_value(req)),
            Self::Sync {
                action: Sync::Run(req),
            } => (CACHE_SYNC_RUN, serde_json::to_value(req)),
            Self::Outbox {
                action: Outbox::List(req),
            } => (CACHE_OUTBOX_LIST, serde_json::to_value(req)),
            Self::Conflicts {
                action: Conflicts::List(req),
            } => (CACHE_CONFLICTS_LIST, serde_json::to_value(req)),
            Self::Conflicts {
                action: Conflicts::Show(req),
            } => (CACHE_CONFLICTS_SHOW, serde_json::to_value(req)),
            Self::Conflicts {
                action: Conflicts::Resolve(mut req),
            } => {
                if matches!(req.keep, Keep::Merged) {
                    let path = req
                        .row_file
                        .as_ref()
                        .ok_or_else(|| ParseError::usage("--keep merged requires --row-file"))?;
                    let bytes = std::fs::read(path)
                        .map_err(|e| ParseError::usage(format!("cannot read merged row: {e}")))?;
                    req.merged =
                        Some(serde_json::from_slice(&bytes).map_err(|e| {
                            ParseError::usage(format!("invalid merged row JSON: {e}"))
                        })?);
                }
                (CACHE_CONFLICTS_RESOLVE, serde_json::to_value(req))
            }
            #[cfg(feature = "cron")]
            Self::Cron { action } => match action {
                super::CronAction::Add(req) => (CRON_ADD, serde_json::to_value(req)),
                super::CronAction::List(req) => (CRON_LIST, serde_json::to_value(req)),
                super::CronAction::Remove(req) => (CRON_REMOVE, serde_json::to_value(req)),
                super::CronAction::Enable(req) => (CRON_ENABLE, serde_json::to_value(req)),
                super::CronAction::Disable(req) => (CRON_DISABLE, serde_json::to_value(req)),
                super::CronAction::Trigger(req) => (CRON_TRIGGER, serde_json::to_value(req)),
            },
        };
        Ok((op, body.map_err(|e| ParseError::usage(e.to_string()))?))
    }
}
