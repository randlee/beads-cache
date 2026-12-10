//! Configuration (contract §2, REQ-BDC-0810): flag > `BD_CACHE__*` env > TOML > default.
//!
//! - `--repo` (env `BD_CACHE__REPO`) is the repository root; the default is
//!   the working directory. There is **no upward search**: the same command
//!   always opens the same file.
//! - `.beads/bd-cache.toml` is read from `<repo>/.beads/` only. A missing
//!   file is the defaults. A top-level `bd` key is ignored with a warning: the
//!   bd binary is never chosen by a checked-in file.
//! - `metadata.json` is read from `$BEADS_DIR` when that is set (in the
//!   environment given to [`crate::run`]), else from `<repo>/.beads/`.
//! - The TOML keys can be overridden from the env under the same name
//!   (`BD_CACHE__CALL_TIMEOUT_S`; `BD_CACHE__SCOPES` comma-separated), and
//!   `--cache-path` wins over both. There is no `[tick]` table: the file
//!   cannot name code to run (REQ-BDC-0724).
//! - The cache file is found by the store's rules or named by `cache_path`;
//!   no consumer path is known (ADR-BDC-0015 amends ADR-CLI-0004).
//!
//! The CLI does not read `.beads/bd-cache.toml` or `metadata.json`. It sends
//! the flag and `BD_CACHE__*` overlay. The daemon reads those files with
//! `FileSource`.
#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "settings are read by the Unix socket client; Windows returns before that"
    )
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use bd_cache_api::{ApiError, SettingsOverlay};
use bd_cache_model::RepoConfig;
use serde_json::{Map, Value, json};

/// `$BEADS_DIR`, forwarded to the daemon rather than read here.
const BEADS_DIR_ENV: &str = "BEADS_DIR";

/// The prefix of every environment override (sc-config's naming rule).
pub(crate) const ENV_PREFIX: &str = "BD_CACHE__";

/// The `details.source` of a refusal this crate decides itself: an env value
/// that does not parse.
const SOURCE_ENV: &str = "bdc_env_invalid";

/// The env keys (after [`ENV_PREFIX`]) bdc reads.
const KNOWN_ENV: &[&str] = &[
    "REPO",
    "BD",
    "LOG",
    "CACHE_PATH",
    "SCOPES",
    "CALL_TIMEOUT_S",
    "MISS_FILL_TIMEOUT_MS",
    "MAX_ATTEMPTS",
];

/// The flags that take part in configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    /// `--repo`.
    pub(crate) repo: Option<String>,
    /// `--cache-path`.
    pub(crate) cache_path: Option<String>,
    /// `--bd`.
    pub(crate) bd: Option<String>,
}

/// Everything a command sends to the daemon.
#[derive(Debug, Clone)]
pub(crate) struct Settings {
    /// The repository root, absolute.
    pub(crate) repo: PathBuf,
    /// Flag and env overrides only. The daemon merges them onto the file.
    pub(crate) overlay: SettingsOverlay,
    /// The bd binary.
    pub(crate) bd: String,
    /// `$BEADS_DIR` from the given environment.
    pub(crate) beads_dir_env: Option<OsString>,
}

impl Settings {
    /// The JSON object the daemon applies over the beads files.
    #[must_use]
    pub(crate) fn overlay(&self) -> &SettingsOverlay {
        &self.overlay
    }
}

/// Resolves the configuration of one command.
///
/// # Errors
///
/// `CONFIG_INVALID` (with `details.source`) for a TOML file that cannot be
/// read or parsed, an env value that does not parse, a merged value that
/// cannot work, or an unresolvable `$BEADS_DIR`. The cache file and
/// `metadata.json` are resolved once, when the cache is opened.
pub(crate) fn resolve(flags: &Flags, env: &BTreeMap<String, String>) -> Result<Settings, ApiError> {
    let repo = repo_root(flags, env)?;
    let mut config = RepoConfig::default();
    apply_env(&mut config, env)?;
    if let Some(path) = &flags.cache_path {
        config.cache_path = Some(PathBuf::from(path));
    }
    validate(&config)?;
    let bd = flags
        .bd
        .clone()
        .or_else(|| env_value(env, "BD").map(str::to_owned))
        .unwrap_or_else(|| "bd".to_owned());
    let beads_dir_env = env
        .get(BEADS_DIR_ENV)
        .filter(|value| !value.is_empty())
        .map(OsString::from);
    if let Some(value) = beads_dir_env.as_deref() {
        std::path::absolute(value).map_err(|error| {
            ApiError::config_invalid(
                "sync_beads_dir_unresolvable",
                format!("$BEADS_DIR cannot be made absolute: {error}"),
                details(&[("key", json!(BEADS_DIR_ENV))]),
            )
        })?;
    }
    Ok(Settings {
        repo,
        overlay: overlay_of(flags, env, &config),
        bd,
        beads_dir_env,
    })
}

fn overlay_of(
    flags: &Flags,
    env: &BTreeMap<String, String>,
    config: &RepoConfig,
) -> SettingsOverlay {
    SettingsOverlay {
        cache_path: if flags.cache_path.is_some() || env_value(env, "CACHE_PATH").is_some() {
            config.cache_path.clone()
        } else {
            None
        },
        scopes: if env_value(env, "SCOPES").is_some() {
            Some(config.scopes.clone())
        } else {
            None
        },
        call_timeout_s: if env_value(env, "CALL_TIMEOUT_S").is_some() {
            config.call_timeout_s
        } else {
            None
        },
        call_timeout_ms: None,
        miss_fill_timeout_ms: if env_value(env, "MISS_FILL_TIMEOUT_MS").is_some() {
            config.miss_fill_timeout_ms
        } else {
            None
        },
        max_attempts: if env_value(env, "MAX_ATTEMPTS").is_some() {
            config.max_attempts
        } else {
            None
        },
    }
}

/// `BD_CACHE__<key>`, when set.
pub(crate) fn env_value<'a>(env: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    env.get(&format!("{ENV_PREFIX}{key}")).map(String::as_str)
}

/// The `BD_CACHE__*` keys bdc does not read (each one is logged as ignored).
pub(crate) fn unknown_env_keys(env: &BTreeMap<String, String>) -> Vec<&str> {
    env.keys()
        .filter_map(|k| k.strip_prefix(ENV_PREFIX))
        .filter(|k| !KNOWN_ENV.contains(k))
        .collect()
}

fn details(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn repo_root(flags: &Flags, env: &BTreeMap<String, String>) -> Result<PathBuf, ApiError> {
    let given = flags
        .repo
        .as_deref()
        .or_else(|| env_value(env, "REPO"))
        .unwrap_or(".");
    std::path::absolute(given).map_err(|e| {
        ApiError::config_invalid(
            "sync_beads_dir_unresolvable",
            format!("the repository root {given:?} cannot be made absolute: {e}"),
            details(&[("key", json!("repo"))]),
        )
    })
}

fn env_invalid(key: &str, value: &str, expected: &str) -> ApiError {
    let name = format!("{ENV_PREFIX}{key}");
    ApiError::config_invalid(
        SOURCE_ENV,
        format!("{name}={value:?} is not {expected}"),
        details(&[
            ("key", json!(key.to_ascii_lowercase())),
            ("env", json!(name)),
        ]),
    )
    .with_suggested_action(format!("set {name} to {expected}, or unset it"))
}

fn env_number<T: std::str::FromStr>(
    env: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<T>, ApiError> {
    env_value(env, key)
        .map(|v| {
            v.trim()
                .parse::<T>()
                .map_err(|_unparsed| env_invalid(key, v, "a positive integer"))
        })
        .transpose()
}

fn comma_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Applies the `BD_CACHE__*` overrides of the TOML keys.
fn apply_env(config: &mut RepoConfig, env: &BTreeMap<String, String>) -> Result<(), ApiError> {
    if let Some(v) = env_value(env, "CACHE_PATH") {
        config.cache_path = Some(PathBuf::from(v));
    }
    if let Some(v) = env_value(env, "SCOPES") {
        config.scopes = comma_list(v);
    }
    if let Some(n) = env_number(env, "CALL_TIMEOUT_S")? {
        config.call_timeout_s = Some(n);
    }
    if let Some(n) = env_number(env, "MISS_FILL_TIMEOUT_MS")? {
        config.miss_fill_timeout_ms = Some(n);
    }
    if let Some(n) = env_number(env, "MAX_ATTEMPTS")? {
        config.max_attempts = Some(n);
    }
    Ok(())
}

/// The merged configuration's values must work, wherever they came from.
fn validate(config: &RepoConfig) -> Result<(), ApiError> {
    config.validate().map_err(|e| {
        ApiError::config_invalid(SOURCE_ENV, e.to_string(), Map::new()).with_suggested_action(
            "give each timeout and max_attempts a value in its range (the detail names it)",
        )
    })?;
    if let Err(bad) = config.configured_scopes() {
        return Err(ApiError::config_invalid(
            SOURCE_ENV,
            format!("scope {:?} is invalid: {}", bad.value, bad.reason),
            details(&[("key", json!("scopes"))]),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn env_overrides_replace_the_toml_values_key_by_key() {
        let mut c = RepoConfig {
            scopes: vec!["a".into()],
            call_timeout_s: Some(9),
            ..RepoConfig::default()
        };
        let applied = apply_env(&mut c, &env(&[("BD_CACHE__SCOPES", "x, y,")]));
        assert!(applied.is_ok(), "{applied:?}");
        assert_eq!(c.scopes, ["x", "y"]);
        assert_eq!(
            c.call_timeout_s,
            Some(9),
            "an unset key keeps the TOML value"
        );
    }

    #[test]
    fn an_env_value_that_does_not_parse_is_config_invalid() {
        let mut c = RepoConfig::default();
        let e = apply_env(&mut c, &env(&[("BD_CACHE__MAX_ATTEMPTS", "lots")])).err();
        assert_eq!(
            e.as_ref().map(ApiError::code),
            Some("BD_CACHE.CONFIG_INVALID")
        );
        let mut c = RepoConfig {
            max_attempts: Some(0),
            ..RepoConfig::default()
        };
        assert!(apply_env(&mut c, &BTreeMap::new()).is_ok());
        assert!(validate(&c).is_err(), "zero attempts cannot work");
    }

    #[test]
    fn unknown_env_keys_are_reported() {
        let e = env(&[
            ("BD_CACHE__FORMAT", "text"),
            ("BD_CACHE__REPO", "r"),
            ("PATH", "p"),
        ]);
        assert_eq!(unknown_env_keys(&e), ["FORMAT"]);
    }
}
