# SPDX-License-Identifier: Apache-2.0
"""``pctsurfcon`` (queue item 3.5-33, a tcsh script) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--real``: recon-all's call on every recorded run, both hemispheres: the contrast's map and its
statistics against the official script's and the run's own.

    python -P validation/probes/fs-cortex/pctsurfcon.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import FS_HOME, VOLATILE, Call, Spec, main, steps, workspace

PROGRAM = "pctsurfcon"

FILES = [
    "mri/rawavg.mgz",
    "mri/orig.mgz",
    "surf/{h}.white",
    "surf/{h}.thickness",
    "label/{h}.cortex.label",
    "label/{h}.aparc.annot",
]
CWD = "subj/scripts"
#: Lines of a statistics table that name the run or its folder, beside :data:`harness.VOLATILE`'s.
TIMES = ("# ColorTable", "# InVolFile", "# cwd", "# AnnotationFile", "# subjectname", "# Annot ")
FREESURFER = str(workspace() / FS_HOME)


def hemisphere(argv: list[str]) -> str:
    return "lh" if any(a.startswith("--lh") for a in argv) else "rh"


def digest(p: Path) -> str:
    """The SHA-256 of a map, or of a statistics table without what differs in every run."""
    b = p.read_bytes()
    if p.suffix == ".mgh" or b[:4] == bytes([0, 0, 0, 1]):
        return hashlib.sha256(b).hexdigest()
    lines = [x for x in b.decode("utf-8", "replace").splitlines()
             if not x.startswith((*VOLATILE, *TIMES))]  # fmt: skip
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        before = {**step["before"], **step.get("between", {})}
        args, hemi = list(step["argv"][1:]), hemisphere(step["argv"])
        args[args.index("--s") + 1] = "subj"
        names = [x.format(h=hemi) for x in FILES if x.format(h=hemi) in before]
        # (any file of the statistics' folder: the script writes there)
        names.append(next(x for x in sorted(before) if x.startswith("stats/")))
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
    digest=digest,
    extra=[("own-folder", ["--s", "subj", "--no-rh"])],
    script=True,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
