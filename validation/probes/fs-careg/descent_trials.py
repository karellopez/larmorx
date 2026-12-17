# SPDX-License-Identifier: Apache-2.0
"""Track A's relay 71: folded states of the small case tried toward the Jacobian-only descent of
GCAMremoveNegativeNodes and its ``neg @`` line (FreeSurfer's functions only, through ``fscareg``,
uncached).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).

Each state: a lattice with a block, slab, half or all of its nodes reflected along an axis (scaled by
``f``), optionally after a registration of no levels (``k...``: the morph's exp_k set); then
``unfold``. Prints the removal's lines and the descent's first and last iterations. Findings: a
reflected block, slab or half is smoothed away in 4 to 38 rounds; a reflection of every node keeps
its folds through the 1,000 rounds but collapses, so the descent ends after one step (dt 0).

    python -P validation/probes/fs-careg/descent_trials.py [names]   (inside scripts/orchestration/boxed.sh)
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check

ws = check.workspace()
exe = check.probe_binary(ws)
case = ws / "oracles/inputs/fs-careg/small"
files = {k: case / k for k in ("small.mgh", "small.gca", "small.lta")}
W_, H, D = 10, 8, 8


def reflect(x0, x1, y0, y1, z0, z1, sp=2.0, axis=0, f=1.0):
    ops = ["lattice", str(sp)]
    for x in range(x0, x1 + 1):
        for y in range(y0, y1 + 1):
            for z in range(z0, z1 + 1):
                p = [sp * x, sp * y, sp * z]
                c = [x0 + x1, y0 + y1, z0 + z1][axis]
                p[axis] = sp * f * (c - [x, y, z][axis])
                ops += ["set", str(x), str(y), str(z), *(repr(v) for v in p)]
    return ops


EXPS = {
    "all": reflect(0, 9, 0, 7, 0, 7),
    "block": reflect(2, 7, 2, 5, 2, 5),
    "slab": reflect(0, 9, 2, 5, 0, 7, axis=1),
    "halfy": reflect(0, 9, 0, 3, 0, 7),
    "halfx": reflect(0, 4, 0, 7, 0, 7),
    "allz": reflect(0, 9, 0, 7, 0, 7, axis=2),
    "alljit": [*reflect(0, 9, 0, 7, 0, 7), "jitter", "3"],
    "all1": reflect(0, 9, 0, 7, 0, 7, sp=1.0),
    "all3": reflect(0, 9, 0, 7, 0, 7, sp=2.5),
    "flat1": reflect(0, 9, 0, 7, 0, 7, f=0.1),
    "flat02": reflect(0, 9, 0, 7, 0, 7, f=0.02),
    "flat003": reflect(0, 9, 0, 7, 0, 7, f=0.003),
}
PRE = ["parm", "levels", "0", "register"]
for k in list(EXPS):
    EXPS["k" + k] = PRE + EXPS[k]
which = sys.argv[1:] or list(EXPS)
for k in which:
    ops = EXPS[k] + ["metric", "parm", "orig_dt", "0", "unfold", "hash"]
    rc, so, se, _ = check.run_official(exe, ws, "descent-exp", files, ops, 1, cache=False)
    lines = so.splitlines()
    keep = [
        ln
        for ln in lines
        if ln.startswith(("iter 0", "after", "starting", "neg ", "orig dt")) or "neg @" in ln
    ]
    its = [ln for ln in lines if ln.startswith("iter ") and "dt=" in ln]
    print(f"== {k}: rc {rc}, {len(lines)} lines, {len(its)} descent iterations")
    for ln in keep[:12]:
        print("  ", ln[:160])
    for ln in its[:3] + its[-3:]:
        print("  >", ln[:160])
    if se.strip():
        print("  stderr:", se.strip().splitlines()[:3])
