// Shared store readiness and error types.

use sc_command::{ErrorKind, OpError};

/// Failure opening the application database.
///
/// The daemon maps this into `sc_runtime::RuntimeError`. This crate does not
/// depend on `sc-runtime`.
#[derive(Debug)]
pub struct StoreOpenError {
    /// Stable code. v0.1 uses `STORE.OPEN`.
    pub code: &'static str,
    /// What happened. This is the store error's message.
    pub cause: String,
    /// How to recover.
    pub recovery: &'static str,
    /// Store detail.
    pub detail: String,
}

impl std::fmt::Display for StoreOpenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&api_types::agent_line(
            self.code,
            &self.cause,
            self.recovery,
        ))
    }
}

impl std::error::Error for StoreOpenError {}

/// Checks that this process can reach its stores.
///
/// The no-database layout has no engine to contact and returns [`Ok`].
/// Every other layout runs a probe statement on each store it opened.
///
/// # Errors
///
/// Returns the store's mapped [`OpError`] when a probe fails.
pub async fn ready(stores: &Stores) -> Result<(), OpError> {
    stores.check_connectivity().await
}
