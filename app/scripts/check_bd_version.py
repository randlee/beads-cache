#!/usr/bin/env python3
"""Check the bd compatibility pin for the generated application."""
import re
import subprocess
import sys
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parent.parent
with (root / "bd-version.toml").open("rb") as pin_file:
    expected = tomllib.load(pin_file)["bd"]["version"]
try:
    result = subprocess.run(["bd", "version"], capture_output=True, text=True, check=True)
except (OSError, subprocess.CalledProcessError) as error:
    sys.exit(f"bd version check failed: {error}")
match = re.match(r"bd version (\S+)", result.stdout)
actual = match.group(1) if match else "unrecognized output"
if actual != expected:
    sys.exit(f"bd version mismatch: expected {expected}, got {actual}")
print(f"bd {actual}")
