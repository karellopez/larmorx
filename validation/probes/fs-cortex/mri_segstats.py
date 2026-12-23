# SPDX-License-Identifier: Apache-2.0
"""``mri_segstats``' brain volume statistics without their cache (queue item 3.5-36): the commands
are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The program itself has its own probe (``validation/probes/fs-segstats/``); recon-all always leaves
``stats/brainvol.stats`` before it runs, so no recorded step computes the statistics. Here the
recorded ``aseg.stats`` call of every classic and v8 run, without ``--pv`` (its partial volumes are
the other probe's and take most of the time) and without the cache: computed and written, and with
``--no-cached``; on every third run also ``--qa-stats``, which reads the same statistics.

    python -P validation/probes/fs-cortex/mri_segstats.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import VOLATILE, Call, Spec, main, steps, values

PROGRAM = "mri_segstats"
FILES = (
    "mri/aseg.mgz", "mri/aseg.presurf.mgz", "mri/brainmask.mgz", "mri/norm.mgz", "mri/ribbon.mgz",
    "mri/transforms/talairach.xfm",
    *(f"surf/{h}.{s}" for h in ("lh", "rh") for s in ("white", "pial", "orig.nofix")),
)  # fmt: skip
QA = ("mri/aparc+aseg.mgz", "mri/wm.mgz", "mri/brainmask.auto.mgz", "mri/aseg.auto.mgz",
      *(f"{f}/{h}.{s}" for h in ("lh", "rh")
        for f, s in (("surf", "w-g.pct.mgh"), ("label", "cortex.label"))))  # fmt: skip


def digest(p: Path) -> str:
    """A table's SHA-256 without the machine's lines and the times of the files it names."""
    lines = p.read_text(encoding="utf-8").splitlines()
    kept = [x for x in lines if "TimeStamp" not in x and not x.startswith(VOLATILE)]
    return hashlib.sha256("\n".join(kept).encode()).hexdigest()


def numbers(p: Path) -> np.ndarray:
    """A table's numbers (none for the cache ``--no-cached`` does not write)."""
    return values(p) if p.exists() else np.array([])


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        if "stats/aseg.stats" not in words or "-1thread" in str(record):
            continue
        subject = words[words.index("--subject") + 1]
        at = words.index("--pv")
        words = words[:at] + words[at + 2 :]
        before = {**step["before"], **step.get("between", {})}
        files = {f"{subject}/{x}": before[x] for x in FILES}
        files[f"{subject}/stats/.keep"] = Path(__file__)
        table = f"{subject}/stats/aseg.stats"
        cache = f"{subject}/stats/brainvol.stats"
        env = {"SUBJECTS_DIR": ".."}
        out += [
            Call("computed", words, files, [table, cache], cwd=subject, env=env),
            Call("no-cached", [*words, "--no-cached"], files, [table, cache], cwd=subject, env=env),
        ]
        if n % 3 == 0:
            qa = {**files, **{f"{subject}/{x}": before[x] for x in QA if x in before}}
            out.append(Call("qa-stats", ["--qa-stats", subject, "stats/qa.txt"], qa,
                            [f"{subject}/stats/qa.txt", cache], cwd=subject, env=env))  # fmt: skip
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: [c for c in calls(record, 1) if c.form == "no-cached"],
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8",
               "ds004173-sub-603309-classic", "ds005454-sub-16-v8"],
    digest=digest,
    values=numbers,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
