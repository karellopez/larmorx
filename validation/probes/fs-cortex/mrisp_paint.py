# SPDX-License-Identifier: Apache-2.0
"""``mrisp_paint`` (queue item 3.5-16) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded call (``mrisp_paint -a 5 <atlas>.tif#6 ../surf/<hemi>.sphere.reg
../surf/<hemi>.avg_curv`` in the subject's ``scripts`` folder) on every recorded run, both
hemispheres; on every third run also the frame normalized by the next one's variance, the root of
the variance frame, and the subject's own sulcal depth compared (``-variance``).

    python -P validation/probes/fs-cortex/mrisp_paint.py --golden --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, curvature_values, main, steps

PROGRAM = "mrisp_paint"


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        atlas, surf, curv = words[-3], words[-2].removeprefix("../"), words[-1].removeprefix("../")
        hemi = Path(surf).name[:2]
        files = {surf: step["before"][surf]}
        name = f"surf/{hemi}.avg_curv"
        out.append(Call(f"{hemi} recorded", words, files, [name], recorded=step["outputs"]))
        if n % 3 == 0:
            tif = atlas.split("#")[0]
            tail = [words[-2], words[-1]]
            sulc = f"subj/surf/{hemi}.sulc"
            own = {**files, sulc: step["before"][f"surf/{hemi}.sulc"]}
            out += [
                Call(f"{hemi} normalized", ["-n", f"{tif}#3", *tail], files, [curv]),
                Call(f"{hemi} root", ["-s", "-f", "7", tif, *tail], files, [curv]),
                Call(f"{hemi} variance", ["-sdir", "..", "-variance", "subj", hemi, "1",
                                          f"{tif}#3", *tail], own, [curv]),
            ]  # fmt: skip
    return out


def time_calls(record: Path) -> list[Call]:
    return [c for c in calls(record, 1) if c.form.endswith("recorded")]


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=time_calls,
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8",
               "ds004173-sub-603309-classic", "ds005454-sub-16-v8"],
    extra=[
        ("missing-volume", ["missing.mgh", "lh.round", "lh.o"]),
        ("missing-folder", ["map.tif#2", "lh.round", "nodir/lh.o"]),
        ("missing-folder-surface", ["-coords", "white", "map.tif", "lh.round", "nodir/lh.o"]),
        ("long-subjects-folder", ["-SDIR", "d" * 1024, "map.tif", "lh.round", "lh.o"]),
        ("long-name", ["-SDIR", "/".join(["d" * 200] * 5 + ["d" * 12]), "-variance", "subj", "lh", "1",
                       "map.tif", "lh.round", "lh.o"]),
    ],
    values=curvature_values,
    refused=lambda a: a[:1] == "-" and a[1:2].upper() == "V" and a.lower() != "-variance",
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
