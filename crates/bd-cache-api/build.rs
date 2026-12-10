//! Reads `P_tmpdir` from the host C library so the socket directory is the
//! platform's short temporary directory. The path is not written in the crate.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    if let Err(error) = write_p_tmpdir() {
        eprintln!("bd-cache-api build: {error}");
        std::process::exit(1);
    }
}

fn write_p_tmpdir() -> Result<(), String> {
    let out = PathBuf::from(std::env::var("OUT_DIR").map_err(|error| error.to_string())?);
    let target = std::env::var("TARGET").unwrap_or_default();
    let path = if target.contains("windows") {
        String::new()
    } else {
        probe_p_tmpdir(&out).unwrap_or_default()
    };
    let trimmed = path.trim_end_matches('\0').trim_end_matches('/');
    std::fs::write(out.join("p_tmpdir.txt"), trimmed).map_err(|error| error.to_string())
}

fn probe_p_tmpdir(out: &Path) -> Option<String> {
    let source = out.join("p_tmpdir.c");
    std::fs::write(
        &source,
        "#include <stdio.h>\nint main(void){printf(\"%s\", P_tmpdir);return 0;}\n",
    )
    .ok()?;
    let bin = out.join("p_tmpdir-probe");
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let compiled = Command::new(&cc)
        .arg(&source)
        .arg("-o")
        .arg(&bin)
        .status()
        .ok()?;
    if !compiled.success() {
        return None;
    }
    let output = Command::new(&bin).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
