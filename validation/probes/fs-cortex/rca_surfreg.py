# SPDX-License-Identifier: Apache-2.0
"""``rca-surfreg`` (queue item 3.5-31, a tcsh script) against the port: the commands are
:mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--real``: recon-all's call on every recorded run (the two registrations take 5 to 25 minutes in
FreeSurfer): the registered spheres against the official script's and the run's own. ``--runs`` of
the environment ``RCA_RUNS`` (names, comma-separated) keeps some of them.

    python -P validation/probes/fs-cortex/rca_surfreg.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import FS_HOME, Call, Spec, main, steps, workspace

PROGRAM = "rca-surfreg"
FREESURFER = str(workspace() / FS_HOME)
PARTS = ("sphere", "curv", "sulc", "smoothwm", "inflated.H")


def calls(record: Path, n: int) -> list[Call]:
    wanted = os.environ.get("RCA_RUNS")
    if wanted and record.parent.name not in wanted.split(","):
        return []
    out = []
    for step in steps(record, PROGRAM):
        before = {**step["before"], **step.get("between", {})}
        args = list(step["argv"][1:])
        args[args.index("--s") + 1] = "subj"
        names = [f"surf/{h}.{p}" for h in ("lh", "rh") for p in PARTS]
        made = {k: v for k, v in step["outputs"].items() if ".log" not in k}
        out.append(Call("call", args, {f"subj/{x}": before[x] for x in names if x in before},
                        [f"subj/{x}" for x in made], cwd="subj/scripts",
                        recorded={f"subj/{x}": v for x, v in made.items()},
                        env={"SUBJECTS_DIR": "<case>", "FREESURFER": FREESURFER}))  # fmt: skip
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000228-sub-pixar008-v8"],
    extra=[("own-log", ["--s", "reg", "--lh", "--dontrun"])],
    script=True,
)

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
