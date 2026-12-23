//! Explicit administration stubs until the earlier-wave durable services exist.
//!
//! This scratch module proves operation types and registration only. Every call
//! fails rather than reporting a successful change against an invented store.

use sc_command::{ErrorKind, OpError};

macro_rules! stub {
    ($name:ident, $request:ty) => {
        #[doc = "Returns the unavailable-service error for the prototype registration."]
        ///
        /// # Errors
        /// Always fails because this scaffold has no durable cache services.
        pub async fn $name(_request: $request) -> Result<api_types::CacheOutput, OpError> {
            Err(OpError::from_code(
                ErrorKind::Unavailable,
                "CACHE.NOT_READY",
                "cache service is not configured",
            ))
        }
    };
}
stub!(scopes_list, api_types::DbArg);
stub!(scopes_add, api_types::ScopeAdd);
stub!(scopes_remove, api_types::ScopeRef);
stub!(sync_run, api_types::SyncRun);
stub!(outbox_list, api_types::OutboxList);
stub!(conflicts_list, api_types::DbArg);
stub!(conflicts_show, api_types::ConflictRef);
stub!(conflicts_resolve, api_types::ConflictResolve);
