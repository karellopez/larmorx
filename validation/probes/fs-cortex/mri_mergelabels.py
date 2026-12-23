# SPDX-License-Identifier: Apache-2.0
"""``mri_mergelabels`` (queue item 3.5-30, a tcsh script) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``label-cortex --fix-ga`` runs it (v8 stream): no step of its own; the golden cases are its check.

    python -P validation/probes/fs-cortex/mri_mergelabels.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main

PROGRAM = "mri_mergelabels"


def calls(record: Path, n: int) -> list[Call]:
    return []  # (no recorded step: the scripts that run it are replayed)


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("folder-stack", ["-i", "stack.label", "-i", "a.label", "-o", "./out.label"]),
        ("backslashes", ["-i", "slash.label", "-i", "a.label", "-o", "/dev/stdout"]),
        ("missing-folder", ["-i", "a.label", "-i", "b.label", "-o", "a.label/x/y"]),
    ],
    script=True,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
