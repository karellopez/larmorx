# SPDX-License-Identifier: Apache-2.0
"""``mri_volsynth`` (no queue item; ``fscalc`` runs it) against the port: the commands are
:mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

No recorded step runs it. ``--real``: on every recorded run's ``mri/orig.mgz`` (256^3) as the
template, fscalc's constant volume, Gaussian noise smoothed in space, a chi-squared and an F field
smoothed and rescaled, voxel indices, and a curvature file of the left hemisphere.

    python -P validation/probes/fs-cortex/mri_volsynth.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import hashlib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps

PROGRAM = "mri_volsynth"


def digest(p: Path) -> str:
    """A volume's SHA-256 without its command lines (tag 3), which ``--rescale`` empties in
    FreeSurfer's (FS-2135)."""
    b = p.read_bytes()
    line = re.search(rb"\0\0\0\x03(?:.{8}ProgramName:|\0{7}\x01\0)", b, re.DOTALL)
    return hashlib.sha256(b[: line.start()] if line else b).hexdigest()


def calls(record: Path, n: int) -> list[Call]:
    if "-1thread" in str(record):
        return []
    # (the last step that knows the final surfaces and volumes)
    step = steps(record, "mri_segstats")[-1]
    before = {**step["before"], **step.get("between", {})}
    volume = {"orig.mgz": before["mri/orig.mgz"]}
    surface = {f"subj/surf/lh.{x}": before[f"surf/lh.{x}"] for x in ("orig", "thickness")}
    on = ["--template", "orig.mgz", "--o", "x.mgh", "--seed", "53"]
    forms = {
        # (the first is the memory test's)
        "noise": [*on, "--fwhm", "4"],
        "constant": [*on, "--pdf", "const", "--val-a", "3.25"],
    }
    if n % 3 == 0:
        forms |= {
            "indices": [*on, "--pdf", "indexno"],
            "chi2": [*on, "--pdf", "chi2", "--dof", "7", "--fwhm", "4", "--rescale"],
            "F-ratio": [*on, "--pdf", "Fr", "--dof-num", "3", "--dof", "9", "--precision", "short"],
        }
    out = [Call(k, a, volume, ["x.mgh"], cwd=".") for k, a in forms.items()]
    out.append(Call("curv", ["--curv", "subj", "lh", "--o", "x.curv", "--seed", "53"], surface,
                    ["x.curv"], cwd=".", env={"SUBJECTS_DIR": "."}))  # fmt: skip
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    digest=digest,
    time_runs=["ds000005-sub-01-classic"],
    extra=[
        ("missing-template", ["--seed", "53", "--template", "missing.mgz", "--o", "x.mgz"]),
        ("missing-mask", ["--hsynth", "t.mgz", "missing.mgz", "0", "h.mgz"]),
        ("missing-residuals", ["--hsynth", "missing.mgz", "ones.mgz", "0", "h.mgz"]),
        ("long-names", ["--seed", "53", "--curv", "s" * 1000, "lh", "--o", "x.curv"]),
    ],
)

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
