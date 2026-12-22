#!/usr/bin/env python3
"""Regenerate in a temporary file and compare it with the checked-in output."""
import difflib
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
manifest = root / "tools/v0-codegen/Cargo.toml"
checked_in = root / "crates/sc-beads/src/v0/generated.rs"
with tempfile.TemporaryDirectory(prefix="bdc-v0-regen-") as temporary:
    output = Path(temporary) / "generated.rs"
    subprocess.run(["cargo", "run", "--quiet", "--locked", "-j", "2", "--manifest-path", str(manifest), "--", str(output)], check=True)
    expected = checked_in.read_text()
    actual = output.read_text()
    if expected != actual:
        sys.stdout.writelines(difflib.unified_diff(expected.splitlines(keepends=True), actual.splitlines(keepends=True), fromfile=str(checked_in), tofile="regenerated"))
        sys.exit("v0 generation differs")
print("v0 generated types are current")
