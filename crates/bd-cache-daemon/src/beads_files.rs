//! Beads files through sc-config `FileSource` layers.
//!
//! `sc_config::load` is not used. A missing `bd-cache.toml` contributes
//! nothing. `metadata.json` supplies `dolt_database` and `project_id`.

use std::path::{Path, PathBuf};

use bd_cache_model::{CacheError, RepoConfig, StoreCause};
use bd_cache_store::{
    BeadsDirError, BeadsDirOverride, CacheLocation, ConfigLoadError, DatabaseIdentity,
    DoltDatabase, ProjectId, beads_dir,
};
use sc_config::{FileSource, Layers};

/// Repository settings and the database identity those files name.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedBeads {
    /// `.beads/bd-cache.toml`, or the defaults when that file is absent.
    pub config: RepoConfig,
    /// `dolt_database` and `project_id` from `metadata.json`.
    pub identity: DatabaseIdentity,
    /// The cache file those two values select.
    pub cache_path: PathBuf,
    /// A top-level `bd` key was dropped before `RepoConfig` saw the value.
    pub bd_key_stripped: bool,
}

/// Why a beads file could not be loaded.
#[derive(Debug)]
pub enum BeadsLoadError {
    /// `$BEADS_DIR` is set and not usable.
    BeadsDir(BeadsDirError),
    /// `bd-cache.toml` is present and refused.
    Config(ConfigLoadError),
    /// `metadata.json` did not supply the identity.
    Identity(CacheError),
    /// `bd-cache.toml` was present and refused. Display names the file; the
    /// loader error is [`Error::source`](std::error::Error::source) only.
    Toml {
        /// The file.
        path: PathBuf,
        /// The loader or decode error.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

impl std::fmt::Display for BeadsLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BeadsDir(_) => formatter.write_str("$BEADS_DIR is not usable"),
            Self::Config(_) => formatter.write_str("bd-cache.toml was refused"),
            Self::Identity(_) => formatter.write_str("metadata.json did not supply the identity"),
            Self::Toml { path, .. } => {
                write!(formatter, "invalid {}", path.display())
            }
        }
    }
}

impl std::error::Error for BeadsLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BeadsDir(error) => Some(error),
            Self::Config(error) => Some(error),
            Self::Identity(error) => Some(error),
            Self::Toml { source, .. } => Some(source.as_ref()),
        }
    }
}

/// Loads `<repo>/.beads/bd-cache.toml` and `metadata.json`.
///
/// The config file is always the repository's. `$BEADS_DIR`, when set, is
/// only the beads database (`metadata.json` and what `bd` is given).
///
/// # Errors
///
/// A bad override, a present toml that does not parse, or a metadata file
/// that lacks the two identity fields.
pub fn load(repo: &Path) -> Result<LoadedBeads, BeadsLoadError> {
    let override_dir = BeadsDirOverride::from_env().map_err(BeadsLoadError::BeadsDir)?;
    let beads = beads_dir(repo, override_dir.as_ref());
    let config_dir = repo.join(".beads");
    let toml_path = config_dir.join("bd-cache.toml");
    let loaded = Layers::new()
        .push(FileSource::new(&toml_path).optional())
        .load::<serde_json::Value>()
        .map_err(|error| BeadsLoadError::Toml {
            path: toml_path,
            source: Box::new(error),
        })?;
    let (value, bd_key_stripped) = strip_bd(loaded);
    let config: RepoConfig =
        serde_json::from_value(value).map_err(|error| BeadsLoadError::Toml {
            path: config_dir.join("bd-cache.toml"),
            source: Box::new(error),
        })?;
    if let Err(error) = config.configured_scopes() {
        return Err(BeadsLoadError::Config(ConfigLoadError::Scope {
            path: config_dir.join("bd-cache.toml"),
            source: error,
        }));
    }
    let identity = read_identity(&beads.join("metadata.json"))?;
    let location = CacheLocation::from_loaded(repo, &config, identity.clone());
    Ok(LoadedBeads {
        config,
        identity: location.identity,
        cache_path: location.cache_path,
        bd_key_stripped,
    })
}

fn strip_bd(mut value: serde_json::Value) -> (serde_json::Value, bool) {
    let stripped = value
        .as_object_mut()
        .is_some_and(|object| object.remove("bd").is_some());
    if stripped {
        tracing::warn!("dropped top-level bd key from .beads/bd-cache.toml");
    }
    (value, stripped)
}

fn read_identity(path: &Path) -> Result<DatabaseIdentity, BeadsLoadError> {
    #[derive(serde::Deserialize)]
    struct MetadataFile {
        dolt_database: String,
        project_id: String,
    }
    let file = Layers::new()
        .push(FileSource::new(path))
        .load::<MetadataFile>()
        .map_err(|error| {
            BeadsLoadError::Identity(CacheError::NoDatabase {
                detail: format!(
                    "cannot read dolt_database/project_id from {}",
                    path.display()
                ),
                source: Some(StoreCause::new(error)),
            })
        })?;
    let dolt_database = DoltDatabase::new(file.dolt_database).map_err(|error| {
        BeadsLoadError::Identity(CacheError::NoDatabase {
            detail: error.detail().to_owned(),
            source: None,
        })
    })?;
    let project_id = ProjectId::new(file.project_id).map_err(|error| {
        BeadsLoadError::Identity(CacheError::NoDatabase {
            detail: error.detail().to_owned(),
            source: None,
        })
    })?;
    Ok(DatabaseIdentity {
        dolt_database,
        project_id,
    })
}
