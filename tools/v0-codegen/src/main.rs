use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let yaml = fs::read_to_string(root.join("crates/sc-beads/openapi/openapi.v0.yaml"))?;
    let text = v0_codegen::generate(&yaml)?;
    let out = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("crates/sc-beads/src/v0/generated.rs"));
    fs::write(out, text)?;
    Ok(())
}
