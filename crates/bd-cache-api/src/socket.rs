//! The daemon socket both starters compute.
//!
//! `bdc` and the Python `Cache` handle call [`daemon_socket_path`] with the
//! same inputs, including the client environment. A repository path is too
//! long for a Unix socket name on macOS (`SUN_LEN`), so the file lives in a
//! short platform runtime directory.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// What names one daemon for a repository.
#[derive(Debug)]
pub struct SocketParts<'a> {
    /// The repository root.
    pub repo: &'a Path,
    /// The `bd` binary the daemon's jobs spawn.
    pub bd: &'a str,
    /// `$BEADS_DIR`, when the client set it.
    pub beads_dir: Option<&'a Path>,
    /// The settings overlay, already canonical JSON.
    pub overlay_json: &'a str,
    /// The bytes of `.beads/bd-cache.toml` (empty when the file is absent).
    pub toml_bytes: &'a [u8],
    /// The client environment, as `(name, value)` pairs.
    pub env: &'a [(String, String)],
}

/// Sorts the keys of a JSON object so two overlays hash the same.
///
/// A non-object becomes `{}`. Serialization of an object of strings and
/// numbers does not fail.
#[must_use]
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(_) => {
            let mut out = String::new();
            write_json(value, &mut out);
            out
        }
        _ => "{}".to_owned(),
    }
}

fn write_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(&number.to_string()),
        Value::String(text) => write_string(text, out),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                if let Some(item) = map.get(*key) {
                    write_json(item, out);
                } else {
                    out.push_str("null");
                }
            }
            out.push('}');
        }
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// The FNV-1a fingerprint of `env`, independent of pair order.
#[must_use]
pub fn env_fingerprint(env: &[(String, String)]) -> u64 {
    let mut pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    pairs.sort_unstable();
    let mut hash = FNV_OFFSET;
    for (key, value) in pairs {
        hash ^= fnv_bytes(key.as_bytes());
        hash = hash.wrapping_mul(FNV_PRIME);
        hash ^= fnv_bytes(value.as_bytes());
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// The socket file for `parts`.
///
/// The directory is [`daemon_runtime_dir`], not a path spelled in this crate
/// as a temporary directory of one operating system.
#[must_use]
pub fn daemon_socket_path(parts: &SocketParts<'_>) -> PathBuf {
    daemon_runtime_dir().join(format!("bdc-{}.sock", generation(parts)))
}

/// The daemon binary's file name on this platform.
///
/// Unix is `bd-cache-daemon`. Windows is `bd-cache-daemon.exe`.
#[must_use]
pub const fn daemon_executable_name() -> &'static str {
    if cfg!(windows) {
        "bd-cache-daemon.exe"
    } else {
        "bd-cache-daemon"
    }
}

/// The file beside the generation socket where Windows writes `127.0.0.1:<port>`.
///
/// The name is the socket path with `.endpoint` appended, the same way the CLI
/// names the pid file. Unix production does not write it.
#[must_use]
pub fn daemon_endpoint_file(socket: &Path) -> PathBuf {
    let mut path = socket.as_os_str().to_owned();
    path.push(".endpoint");
    PathBuf::from(path)
}

/// A published TCP address. Only `127.0.0.1` is accepted.
#[must_use]
pub fn loopback_endpoint(text: &str) -> Option<std::net::SocketAddr> {
    let addr: std::net::SocketAddr = text.trim().parse().ok()?;
    (addr.ip() == std::net::Ipv4Addr::LOCALHOST).then_some(addr)
}

/// A short directory a Unix socket name still fits in, or the platform
/// runtime directory on Windows.
#[must_use]
pub fn daemon_runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BD_CACHE_RUNTIME_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(|dir| PathBuf::from(dir).join("bd-cache").join("run"))
            .or_else(|| std::env::var_os("TEMP").map(PathBuf::from))
            .unwrap_or_else(std::env::temp_dir)
    }
    #[cfg(not(windows))]
    {
        short_unix_runtime_dir()
    }
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// `sun_path` is 104 bytes on Darwin, including the trailing NUL.
#[cfg(not(windows))]
const SUN_LEN: usize = 104;

fn generation(parts: &SocketParts<'_>) -> u64 {
    let beads = match parts.beads_dir {
        Some(dir) => dir.display().to_string(),
        None => String::new(),
    };
    fnv(&format!(
        "{}|{}|{beads}|{}|{}|{}",
        parts.repo.display(),
        parts.bd,
        parts.overlay_json,
        fnv_bytes(parts.toml_bytes),
        env_fingerprint(parts.env)
    ))
}

fn fnv(text: &str) -> u64 {
    fnv_bytes(text.as_bytes())
}

fn fnv_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(not(windows))]
fn short_unix_runtime_dir() -> PathBuf {
    let name = "bdc-18446744073709551615.sock";
    let fits = |dir: &std::ffi::OsStr| dir.len().saturating_add(1 + name.len()) < SUN_LEN;
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        && fits(&dir)
    {
        return PathBuf::from(dir);
    }
    #[cfg(unix)]
    {
        let system = system_tmpdir();
        if fits(system.as_os_str()) {
            return system;
        }
    }
    std::env::temp_dir()
}

/// The C library's temporary directory (`P_tmpdir`), read at build time from
/// `<stdio.h>`. On Darwin that is the short system directory a Unix socket
/// name fits in. The path is not written in this crate.
#[cfg(unix)]
fn system_tmpdir() -> PathBuf {
    let text = include_str!(concat!(env!("OUT_DIR"), "/p_tmpdir.txt"));
    let trimmed = text.trim_end_matches('\0').trim_end_matches('/');
    if trimmed.is_empty() {
        std::env::temp_dir()
    } else {
        PathBuf::from(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_callers_with_the_same_inputs_name_the_same_socket() {
        let env = [
            ("HOME".to_owned(), "/home/dev".to_owned()),
            ("PATH".to_owned(), "/usr/bin".to_owned()),
        ];
        let overlay = canonical_json(&serde_json::json!({"scopes": ["x"], "max_attempts": 2}));
        let first = daemon_socket_path(&SocketParts {
            repo: Path::new("/repo"),
            bd: "bd",
            beads_dir: None,
            overlay_json: &overlay,
            toml_bytes: b"scopes = [\"x\"]\n",
            env: &env,
        });
        let second = daemon_socket_path(&SocketParts {
            repo: Path::new("/repo"),
            bd: "bd",
            beads_dir: None,
            overlay_json: &overlay,
            toml_bytes: b"scopes = [\"x\"]\n",
            env: &env,
        });
        assert_eq!(first, second);
        let changed = daemon_socket_path(&SocketParts {
            repo: Path::new("/repo"),
            bd: "bd",
            beads_dir: None,
            overlay_json: &overlay,
            toml_bytes: b"scopes = [\"x\"]\n",
            env: &[("HOME".to_owned(), "/elsewhere".to_owned())],
        });
        assert_ne!(first, changed);
    }

    #[cfg(unix)]
    #[test]
    fn the_socket_path_fits_a_unix_socket_name() {
        let path = daemon_socket_path(&SocketParts {
            repo: Path::new("/repo"),
            bd: "bd",
            beads_dir: None,
            overlay_json: "{}",
            toml_bytes: b"",
            env: &[],
        });
        assert!(path.as_os_str().len() < SUN_LEN, "{}", path.display());
    }

    #[test]
    fn the_endpoint_file_sits_beside_the_socket_and_accepts_only_loopback() {
        let socket = Path::new("/tmp/bdc-1.sock");
        assert_eq!(
            daemon_endpoint_file(socket),
            PathBuf::from("/tmp/bdc-1.sock.endpoint")
        );
        assert_eq!(
            loopback_endpoint("127.0.0.1:9\n").map(|addr| addr.port()),
            Some(9)
        );
        assert!(loopback_endpoint("0.0.0.0:9").is_none());
        assert!(loopback_endpoint("[::1]:9").is_none());
    }

    #[test]
    fn the_daemon_executable_uses_the_platform_name() {
        let name = daemon_executable_name();
        #[cfg(unix)]
        assert_eq!(name, "bd-cache-daemon");
        #[cfg(windows)]
        assert_eq!(name, "bd-cache-daemon.exe");
    }
}
