# SPDX-License-Identifier: Apache-2.0
"""``label-cortex`` (queue item 3.5-28, a tcsh script) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--real``: recon-all's call on every recorded run, both hemispheres (the classic stream's, and the v8
stream's with ``--fix-ga``): the label against the official script's and the run's own.

    python -P validation/probes/fs-cortex/label_cortex.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import FS_HOME, Call, Spec, main, steps, workspace

PROGRAM = "label-cortex"

FILES = [
    "surf/{h}.white.preaparc",
    "mri/aseg.presurf.mgz",
    "mri/entowm.mgz",
    "mri/orig.mgz",
    "mri/transforms/talairach.xfm",
]
CWD = "subj/mri"
FREESURFER = str(workspace() / FS_HOME)


def hemisphere(argv: list[str]) -> str:
    return "lh" if any(a.startswith("--lh") for a in argv) else "rh"


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        before = {**step["before"], **step.get("between", {})}
        args, hemi = list(step["argv"][1:]), hemisphere(step["argv"])
        args[args.index("--s") + 1] = "subj"
        names = [x.format(h=hemi) for x in FILES if x.format(h=hemi) in before]
        # (the script's log holds the date, the folder, its process number)
        made = {k: v for k, v in step["outputs"].items() if ".log" not in k}
        out.append(Call(f"{hemi} call", args, {f"subj/{x}": before[x] for x in names},
                        [f"subj/{x}" for x in made], cwd=CWD,
                        recorded={f"subj/{x}": v for x, v in made.items()},
                        env={"SUBJECTS_DIR": "<case>", "FREESURFER": FREESURFER}))  # fmt: skip
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[("own-log", ["--s", "subj", "--lh"]), ("both", ["--s", "subj", "--fix-ga"])],
    script=True,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
