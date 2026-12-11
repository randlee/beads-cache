//! The settings overlay the CLI, the daemon, and the Python handle share.
//!
//! Seconds and milliseconds exist only on this JSON boundary. Callers carry a
//! [`std::time::Duration`] and convert through the named functions here.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// One second on the JSON wire, as a duration.
#[must_use]
pub fn duration_from_secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// One millisecond on the JSON wire, as a duration.
#[must_use]
pub fn duration_from_millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A duration as whole milliseconds on the JSON wire.
///
/// A duration past `u64` milliseconds saturates.
#[must_use]
pub fn millis_of(timeout: Duration) -> u64 {
    u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX)
}

/// Flag and environment overrides posted to the daemon.
///
/// The CLI, the Python handle, and the daemon deserialize this one type.
/// `call_timeout_s` and `call_timeout_ms` are the wire; [`Self::call_timeout`]
/// is the duration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsOverlay {
    /// `--cache-path` / `BD_CACHE__CACHE_PATH`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_path: Option<PathBuf>,
    /// `BD_CACHE__SCOPES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<String>>,
    /// Whole seconds. A set `call_timeout_ms` wins in [`Self::call_timeout`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_timeout_s: Option<u64>,
    /// Milliseconds, so a fraction of a second is not truncated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_timeout_ms: Option<u64>,
    /// Milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub miss_fill_timeout_ms: Option<u64>,
    /// `BD_CACHE__MAX_ATTEMPTS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u32>,
}

impl SettingsOverlay {
    /// The per-call cap. Milliseconds win over whole seconds.
    #[must_use]
    pub fn call_timeout(&self) -> Option<Duration> {
        self.call_timeout_ms
            .map(duration_from_millis)
            .or_else(|| self.call_timeout_s.map(duration_from_secs))
    }

    /// The miss-fill cap.
    #[must_use]
    pub fn miss_fill_timeout(&self) -> Option<Duration> {
        self.miss_fill_timeout_ms.map(duration_from_millis)
    }

    /// The JSON object, built field by field.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        if let Some(path) = &self.cache_path {
            map.insert(
                "cache_path".to_owned(),
                Value::String(path.to_string_lossy().into_owned()),
            );
        }
        if let Some(scopes) = &self.scopes {
            map.insert(
                "scopes".to_owned(),
                Value::Array(scopes.iter().cloned().map(Value::String).collect()),
            );
        }
        if let Some(seconds) = self.call_timeout_s {
            map.insert("call_timeout_s".to_owned(), json!(seconds));
        }
        if let Some(millis) = self.call_timeout_ms {
            map.insert("call_timeout_ms".to_owned(), json!(millis));
        }
        if let Some(millis) = self.miss_fill_timeout_ms {
            map.insert("miss_fill_timeout_ms".to_owned(), json!(millis));
        }
        if let Some(attempts) = self.max_attempts {
            map.insert("max_attempts".to_owned(), json!(attempts));
        }
        Value::Object(map)
    }
}
