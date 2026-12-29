# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-bigventricles` on made heads (`../../made.py`): FreeSurfer's lines beside the candidate's, `v.mgz`, the nodes.

    CANDIDATE=<program> WORK=<folder> python -P ventricles.py <larger by mm> <b|f> '<more options>' ...

`-N 0` leaves the ventricles' registration alone, `-MIN_AVGS 16384` its first level: there the nodes agree to 0.0001
voxel. What the comparison settled: the class point of a voxel (the printed fits), the faces' own direction, what the
first RMS is measured with."""

import difflib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from trials import *

made = small.made


def files(larger, kind):
    return {
        "i.mgh": made.head(small.label_small, float(larger), kind == "b"),
        "m.gca": made.atlas(),
    }


if __name__ == "__main__":
    x = files(sys.argv[1], sys.argv[2])
    for options in sys.argv[3:]:
        line = options + " -bigventricles i.mgh m.gca o.m3z"
        a = run(line, x, tag="ventricles")
        b = run(line, x, tag="ventricles-ours", bin=os.environ["CANDIDATE"])
        print("==", sys.argv[1:3], options, "status", a["status"], b["status"])
        for l in list(
            difflib.unified_diff(
                a["output"].splitlines(), b["output"].splitlines(), lineterm="", n=0
            )
        )[2:26]:
            if not l[1:].startswith("Calls"):
                print("  ", l[:150])
        if "v.mgz" in a and "v.mgz" in b:
            print(
                "   v.mgz:",
                int((a["v.mgz"] != 0).sum()),
                "voxels, other",
                int((a["v.mgz"] != b["v.mgz"]).sum()),
            )
        if "morph" in a and "morph" in b:
            e = np.abs(a["morph"]["pos"] - b["morph"]["pos"]).max(-1)
            start = small.label_small.grid(32, 2.0)
            print(
                "   nodes up to",
                e.max(),
                "mean",
                e.mean(),
                "of moves up to",
                np.abs(a["morph"]["pos"] - start).max(),
            )
