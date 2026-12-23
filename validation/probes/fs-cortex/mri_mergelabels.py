# SPDX-License-Identifier: Apache-2.0
"""``mri_mergelabels`` (queue item 3.5-30) against the port: the commands are :mod:`harness`'s.

    python -P validation/probes/fs-cortex/mri_mergelabels.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main

PROGRAM = "mri_mergelabels"


def calls(record: Path, n: int) -> list[Call]:
    return []


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
