# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-TWM`: which side's class it is."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import os
import os
import sys, os

sys.path.insert(0, HERE)
from trials import *

pth = S / "w.gca"
if not pth.exists():
    pth.write_bytes(small.label_small.atlas_bytes(named={3: 2, 42: 60}))
W = pth.read_bytes()
EW = " -T h.lta h.mgh w.gca o.m3z"
Q = "-levels 1 -N 1 -FIXED -A 0 -DT .5 -MAX_GRAD 1000 -LL 0 -J 0 -SMOOTH 0 -NONEG -1 -RESET_AVGS -5 -VF v.txt "


def pts(vox, real=1):
    M = np.array([[-1, 0, 0, 0.5], [0, 0, 1, -0.25], [0, -1, 0, 0], [0, 0, 0, 1.0]])
    M[:3, 3] -= M[:3, :3] @ np.full(3, 32.0)
    if not real:
        M[:3, 3] = [32, -32, 32]
    return (
        "".join("%.4f %.4f %.4f\n" % tuple((M @ [*v, 1])[:3]) for v in vox)
        + f"info\nnumpoints {len(vox)}\nuseRealRAS {real}\n"
    ).encode()


Z = "-levels 1 -N 0 -LL 1 -J 0 -SMOOTH 0 -LABEL 0 -T t.lta i.mgh m.gca o.m3z"
ID = small.label_small.lta(np.eye(4)).encode()


def x_of(cl, pr, q, c=70, m=70.0, extra=""):
    X = {
        "m.gca": mkgca(cl if callable(cl) else (lambda *_: cl), lambda *_: pr),
        "i.mgh": mkvol(np.full((64, 64, 64), c)),
        "t.lta": ID,
    }
    ra = run(Z, X)
    rb = run(extra + "-TWM p.txt " + Z, {**X, "p.txt": pts([np.array(q)])})
    if rb["status"] != "0":
        return rb["status"], rb["errors"][-200:]
    d = init(rb)[0] ** 2 * N - init(ra)[0] ** 2 * N
    return round(70 + (max(d, 0) * 25) ** 0.5, 2), np.unique(ra["morph"]["lab"])


A_ = (17, 70.0, 40.0)
W2 = (2, 120.0, 40.0)
W4 = (41, 140.0, 40.0)
LT = (186, 150.0, 40.0)
RT = (187, 160.0, 40.0)


c = lambda pr: [(l, {2: 120.0, 41: 140.0}.get(l, 70.0), 40.0) for l, _ in pr]
for nm, pr in (
    ("left .25 | right .15 .15", [(24, 0.45), (17, 0.25), (53, 0.15), (41, 0.15)]),
    ("left .1 .1 .1 | right .35", [(24, 0.35), (17, 0.1), (18, 0.1), (2, 0.1), (41, 0.35)]),
    ("left .2 .2 | right .3", [(24, 0.3), (17, 0.2), (2, 0.2), (41, 0.3)]),
    ("77 .3 | right .2 | left .1", [(24, 0.4), (77, 0.3), (41, 0.2), (2, 0.1)]),
    ("26 .3 | right .2", [(24, 0.4), (26, 0.3), (41, 0.2), (2, 0.1)]),
    ("85? 30 .3", [(24, 0.4), (30, 0.3), (41, 0.2), (2, 0.05)]),
    ("78 .3", [(24, 0.4), (78, 0.3), (41, 0.2), (2, 0.05)]),
    ("81 .3", [(24, 0.4), (81, 0.3), (41, 0.2), (2, 0.05)]),
    ("27 .3 / 19 / 25", [(24, 0.4), (25, 0.3), (41, 0.2), (2, 0.05)]),
    ("6 .3", [(24, 0.4), (6, 0.3), (41, 0.2), (2, 0.05)]),
    ("7 .3", [(24, 0.4), (7, 0.3), (41, 0.2), (2, 0.05)]),
    ("1 .3", [(24, 0.4), (1, 0.3), (41, 0.2), (2, 0.05)]),
    ("9 .3", [(24, 0.4), (9, 0.3), (41, 0.2), (2, 0.05)]),
    ("29 .3", [(24, 0.4), (29, 0.3), (41, 0.2), (2, 0.05)]),
    ("32", [(24, 0.4), (32, 0.3), (41, 0.2), (2, 0.05)]),
    ("73", [(24, 0.4), (73, 0.3), (41, 0.2), (2, 0.05)]),
):
    cl = c(pr)
    if not any(l == 41 for l, *_ in cl):
        cl += [W4]
    print(nm, x_of([k for k in cl], pr, [20, 30, 30])[0])
