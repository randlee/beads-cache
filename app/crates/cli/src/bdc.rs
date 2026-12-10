//! First-use Unix-socket client for the product commands.
//!
//! The socket carries the original request JSON. The daemon calls
//! `bd_cache_api::decode`. A start that never accepts the socket is
//! `DAEMON.NOT_RUNNING` (kind `unavailable`, retryable, exit 3), not an
//! `ApiError`.

use std::path::PathBuf;

use sc_command::{Envelope, ErrorKind, OpError};
use sc_transport::{CODE_DAEMON_NOT_RUNNING, Client, Endpoint};
use serde_json::{Value, json};

/// Posts `body` to `POST /ops/bdc` on `endpoint`.
///
/// `body` is the original request JSON plus the command path. This function
/// does not decode it and does not open the cache.
///
/// # Errors
///
/// The transport error. A missing socket is `DAEMON.NOT_RUNNING`.
pub async fn post(endpoint: &Endpoint, body: &Value) -> Result<Envelope<Value>, sc_transport::TransportError> {
    let client = Client::new(endpoint.clone())?;
    client.post("/ops/bdc", body).await
}

/// The envelope a failed first-use start writes. `retryable` is in `details`
/// because the sc-command wire object has no sibling for it.
#[must_use]
pub fn not_running(message: &str) -> Envelope<Value> {
    let error = OpError::from_code(
        ErrorKind::Unavailable,
        CODE_DAEMON_NOT_RUNNING,
        message,
    )
    .with_details(json!({"retryable": true}))
    .with_suggestion("retry the command once the daemon can accept its Unix socket");
    Envelope::failure(error)
}

/// `{app}-daemon` beside this executable, when that path can be named.
#[must_use]
pub fn daemon_binary(app: &str) -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    Some(parent.join(format!("{app}-daemon")))
}
