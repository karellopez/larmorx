# SPDX-License-Identifier: Apache-2.0
"""``mri_brainvol_stats`` (queue item 3.5-03) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded call (``mri_brainvol_stats --subject <subject>``) on every recorded run.

    python -P validation/probes/fs-cortex/mri_brainvol_stats.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps, values

PROGRAM = "mri_brainvol_stats"
FILES = (
    "mri/aseg.mgz",
    "mri/brainmask.mgz",
    "mri/transforms/talairach.xfm",
    *(f"surf/{h}.{s}" for h in ("lh", "rh") for s in ("white", "pial")),
)


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        subject = words[-1]
        before = {**step["before"], **step.get("between", {})}
        files = {f"{subject}/{x}": before[x] for x in FILES}
        files[f"{subject}/stats/.keep"] = Path(__file__)
        recorded = {f"{subject}/{o}": s for o, s in step["outputs"].items()}
        out.append(Call("recorded", words, files, sorted(recorded), cwd=f"{subject}/mri",
                        recorded=recorded, env={"SUBJECTS_DIR": "../.."}))  # fmt: skip
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 1),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8",
               "ds004173-sub-603309-classic", "ds005454-sub-16-v8"],
    extra=[
        ("a-subject-by-path", ["--sd", "./subj/..", "--subject", "subj"]),
    ],
    values=values,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
