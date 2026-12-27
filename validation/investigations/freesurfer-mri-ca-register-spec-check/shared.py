# SPDX-License-Identifier: Apache-2.0
"""The made atlases, morphs and runs of `freesurfer-cleanroom-careg/tools/options/trials.py`, for the scripts beside this file.
`CAREG_TRIALS` names another copy of that folder's parent."""

import os
import sys
from pathlib import Path

HOME = Path(
    os.environ.get(
        "CAREG_TRIALS", Path(__file__).resolve().parent.parent / "freesurfer-cleanroom-careg"
    )
)
sys.path[:0] = [str(HOME / "tools" / "options"), str(HOME)]
os.environ.setdefault("WORK", str(Path(os.environ.get("TMPDIR", "/tmp"))))
import trials  # noqa: E402

__all__ = ["trials"]
