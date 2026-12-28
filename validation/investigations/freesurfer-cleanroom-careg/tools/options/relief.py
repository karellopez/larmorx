# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-uncompress` from a morph with a squeezed place: FreeSurfer's rounds beside the candidate's.

    CANDIDATE=<program> WORK=<folder> python -P relief.py '<options>' ...

Short reliefs agree (the first steps within 0.1 %); one of a hundred rounds (`-rthresh 0.5`) parts after about ten, as
each step's size is a parabola's lowest point that hangs on the energies' last bits."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from trials import *

for options in sys.argv[1:] or [
    "-levels 1 -N 3 -FIXED",
    "-levels 2 -N 40",
    "-levels 1 -N 3 -FIXED -rthresh 0.5",
]:
    line = options + " -uncompress -X q.m3z h.mgh a.gca o.m3z"
    a, b = (
        run(line, tag="relief" + t, bin=p)
        for t, p in (("", None), ("-ours", os.environ["CANDIDATE"]))
    )
    rounds = [
        [l for l in r["output"].splitlines() if "compress" in l and "iter" in l] for r in (a, b)
    ]
    print("==", options, "rounds", *map(len, rounds))
    for u, v in list(zip(*rounds))[:14]:
        print("   F", u.strip(), "\n   o", v.strip())
    e = np.abs(a["morph"]["pos"] - b["morph"]["pos"]).max(-1)
    print("   nodes up to", e.max(), "mean", e.mean())
