# SPDX-License-Identifier: Apache-2.0
"""dcm2niix's options with the port's state: the table of docs/dcm2niix.md is the one options.toml
gives, and (where the workspace has the program's source) no option of the program is missing."""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def test_the_table_is_up_to_date():
    script = ROOT / "validation/investigations/dcm2niix/options.py"
    done = subprocess.run(
        [sys.executable, "-P", str(script), "--check"], capture_output=True, encoding="utf-8"
    )
    assert done.returncode == 0, done.stdout + done.stderr
