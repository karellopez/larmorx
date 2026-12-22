# SPDX-License-Identifier: Apache-2.0
"""``mri_relabel_hypointensities`` (queue item 3.5-01) against the port: the commands are
:mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded call (``mri_relabel_hypointensities aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz``) on
every recorded run; one hemisphere on every third.

    python -P validation/probes/fs-cortex/mri_relabel_hypointensities.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import gzip
import hashlib
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps

PROGRAM = "mri_relabel_hypointensities"


def contents(p: Path) -> bytes:
    """A volume's bytes, uncompressed."""
    b = p.read_bytes()
    return gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b


def voxels(p: Path) -> np.ndarray:
    """The labels of an MGH volume."""
    b = contents(p)
    w, h, d, n, kind = np.frombuffer(b[4:24], ">i4")
    types = {0: "u1", 1: ">i4", 3: ">f4", 4: ">i2", 10: ">u2"}
    return np.frombuffer(b[284:], types[int(kind)], count=w * h * d * n).astype(float)


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        before = {**step["before"], **step.get("between", {})}
        files = {x: before[x] for x in ("mri/aseg.presurf.mgz", "surf/lh.white", "surf/rh.white")}
        recorded = dict(step["outputs"])
        out.append(Call("recorded", words, files, sorted(recorded), cwd="mri", recorded=recorded))
        if n % 3 == 0:
            out.append(Call("right", ["-rh", *words[:2], "o.mgz"], files, ["mri/o.mgz"], cwd="mri"))
    return out


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 1),
    time_runs=["ds000005-sub-01-classic", "ds004173-sub-603309-classic", "ds005454-sub-16-v8"],
    extra=[
        ("missing-segmentation", ["missing.mgh", "surf", "o.mgh"]),
        ("no-output", ["-lh", "aseg.mgh", "small"]),
        ("output-in-missing-folder", ["-lh", "aseg.mgh", "small", "nodir/o.mgh"]),
        ("long-folder", ["aseg.mgh", "d" * 1016, "o.mgh"]),
    ],
    digest=lambda p: hashlib.sha256(contents(p)).hexdigest(),
    values=voxels,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
