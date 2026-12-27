# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-DIST` and `-area`: the energies and directions of an earlier morph."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

h = mo(small.label_small.kept() / "h.m3z")
p = h["pos"]
o = h["orig"]
b = border()
Z = "-levels 1 -N 0 -LL 0 -J 0 -SMOOTH 0 -LABEL 0 -L h.m3z identity.nofile "
e = lambda w, l=Z: init(run(l + w + E0))[0] ** 2 * N
print(
    "DIST 1",
    e("-DIST 1"),
    "DIST 4",
    e("-DIST 4"),
    "area 1",
    e("-area 1"),
    "area 4",
    e("-area 4"),
    "area .01",
    e("-area .01"),
)
ix = np.arange(32)


def nb(q, a, bb, c):
    return q[np.ix_(np.clip(ix + a, 0, 31), np.clip(ix + bb, 0, 31), np.clip(ix + c, 0, 31))]


def ds(nbs, f, inner=False):
    t = 0
    for a, bb, c in nbs:
        d = np.linalg.norm(nb(p, a, bb, c) - p, axis=-1)
        d0 = np.linalg.norm(nb(o, a, bb, c) - o, axis=-1)
        v = f(d, d0)
        v = np.where(b, 0, v) if inner else v
        t += v.sum()
    return t


six = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
al = [k for k in np.ndindex(3, 3, 3) if k != (1, 1, 1)]
al = [(a - 1, bb - 1, c - 1) for a, bb, c in al]
for nm, s in (("6", six), ("26", al)):
    for inn in (0, 1):
        print(
            nm,
            inn,
            "sq",
            ds(s, lambda d, d0: (d - d0) ** 2, inn),
            "/n",
            ds(s, lambda d, d0: (d - d0) ** 2, inn) / len(s),
        )
a1, a2 = areas(p, np.float64)
o1, o2 = areas(o, np.float64)
a0 = 8 * np.linalg.det(IA)
ar = np.nanmean([a1, a2], 0)
for nm, v in (
    ("(a-a0)^2 mean", (ar - a0) ** 2),
    ("each", np.nan_to_num((a1 - a0) ** 2) + np.nan_to_num((a2 - a0) ** 2)),
    ("ratio each", np.nan_to_num((a1 / a0 - 1) ** 2) + np.nan_to_num((a2 / a0 - 1) ** 2)),
    ("ratio", (ar / a0 - 1) ** 2),
):
    v = np.nan_to_num(v)
    print("area", nm, v.sum(), v[~b].sum(), (v * np.sign(1)).sum() / 2)
