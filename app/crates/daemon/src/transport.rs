//! Backend selection independent of process environment and CLI construction.
//!
//! The CLI factory is an explicit earlier-wave seam: the inherited sc-bd-cli
//! prototype has no async backend yet. Composition can supply E1.2's adapter
//! without introducing a third backend or launching `bd serve` here.

use sc_bd_http::{HttpBackend, SecretString, Url};
use sc_beads::{Clock, backend_async::Backend};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Chooses local CLI by default, or an explicitly configured remote mount.
#[derive(Debug, Clone)]
pub enum TransportConfig {
    /// The CLI binary to pass to the earlier-wave factory.
    Cli { bd: PathBuf },
    /// A remote mount with an optional expected project identity.
    Remote {
        url: Url,
        project_id: Option<String>,
    },
}

/// A startup-time backend configuration failure.
#[derive(Debug)]
pub enum ConfigError {
    /// The remote mount contains a query or fragment, or has no HTTP scheme.
    InvalidRemoteUrl(Url),
    /// The earlier-wave CLI factory could not build its adapter.
    Cli(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRemoteUrl(url) => write!(f, "invalid remote bd mount: {url}"),
            Self::Cli(cause) => write!(f, "cannot configure bd CLI: {cause}"),
        }
    }
}
impl std::error::Error for ConfigError {}

/// Selects a backend, reading the token only for a configured remote mount.
///
/// # Errors
/// Returns a URL error or the supplied CLI factory's startup error.
pub fn select_backend(
    cfg: &TransportConfig,
    clock: Arc<dyn Clock>,
    cli: impl FnOnce(&Path) -> Result<Arc<dyn Backend>, ConfigError>,
) -> Result<Arc<dyn Backend>, ConfigError> {
    select_backend_with(cfg, clock, |key| std::env::var(key).ok(), cli)
}

fn select_backend_with(
    cfg: &TransportConfig,
    clock: Arc<dyn Clock>,
    env: impl Fn(&str) -> Option<String>,
    cli: impl FnOnce(&Path) -> Result<Arc<dyn Backend>, ConfigError>,
) -> Result<Arc<dyn Backend>, ConfigError> {
    match cfg {
        TransportConfig::Cli { bd } => cli(bd),
        TransportConfig::Remote { url, project_id } => HttpBackend::new(
            url.clone(),
            env(sc_bd_http::TOKEN_ENV).map(SecretString::from),
            project_id.clone(),
            clock,
        )
        .map(|be| Arc::new(be) as Arc<dyn Backend>)
        .map_err(|e| ConfigError::InvalidRemoteUrl(e.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_beads::testing::{ManualClock, v0::FakeBackend};

    #[test]
    fn cli_default_calls_only_its_factory_with_the_configured_binary() {
        let clock = Arc::new(ManualClock::default());
        let expected: Arc<dyn Backend> = Arc::new(FakeBackend::new(clock.clone()));
        let be = select_backend_with(
            &TransportConfig::Cli {
                bd: "/configured/bd".into(),
            },
            clock,
            |_| panic!("CLI selection must not read HTTP credentials"),
            |path| {
                assert_eq!(path, Path::new("/configured/bd"));
                Ok(expected.clone())
            },
        )
        .unwrap();
        assert!(Arc::ptr_eq(&be, &expected));
    }

    #[test]
    fn remote_selection_reads_supplied_token_and_never_constructs_a_cli() {
        let cfg = TransportConfig::Remote {
            url: Url::parse("https://bd.test/db/p").unwrap(),
            project_id: Some("expected".into()),
        };
        let result = select_backend_with(
            &cfg,
            Arc::new(ManualClock::default()),
            |key| {
                assert_eq!(key, "BEADS_HTTP_TOKEN");
                Some("token".into())
            },
            |_| panic!("remote configuration must not start or configure CLI"),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn query_or_fragment_remote_url_is_a_startup_error() {
        for url in ["https://bd.test/db/p?q=x", "https://bd.test/db/p#x"] {
            let cfg = TransportConfig::Remote {
                url: Url::parse(url).unwrap(),
                project_id: None,
            };
            assert!(matches!(
                select_backend_with(
                    &cfg,
                    Arc::new(ManualClock::default()),
                    |_| None,
                    |_| panic!("invalid URL must not fall back to CLI")
                ),
                Err(ConfigError::InvalidRemoteUrl(_))
            ));
        }
    }
}
