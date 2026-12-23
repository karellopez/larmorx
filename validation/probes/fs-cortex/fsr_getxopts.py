# SPDX-License-Identifier: Apache-2.0
"""``fsr-getxopts`` (queue item 3.5-35, a tcsh script) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``label-cortex`` and ``rca-surfreg`` run it (v8 stream): no step of its own; the golden cases are its check.

    python -P validation/probes/fs-cortex/fsr_getxopts.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main

PROGRAM = "fsr-getxopts"


def calls(record: Path, n: int) -> list[Call]:
    return []  # (no recorded step: the scripts that run it are replayed)


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("folder-stack", ["deep", "stack.txt"]),
        ("backslashes", ["slash", "stack.txt"]),
        ("no-new-line", ["-n", "stack.txt"]),
    ],
    script=True,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
