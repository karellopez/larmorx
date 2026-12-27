# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-TL` with an earlier morph; `-MAP` far from every class."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

h = mo(small.label_small.kept() / "h.m3z")
P = placed()
G = small.label_small.grid(32, 2.0)


def d(nm, x):
    print(
        "  ",
        nm,
        {
            k: round(float(np.abs(x - v).max()), 4)
            for k, v in (
                ("given", h["pos"]),
                ("affine", P),
                ("identity", G),
                ("affine of affine", (P @ IA[:3, :3].T + IA[:3, 3])),
                ("L forward", (G @ A44[:3, :3].T + A44[:3, 3])),
            )
        },
    )


for l in (
    "-TL a.gca -L h.m3z identity.nofile h.mgh a.gca o.m3z",
    "-TL a.gca -L h.m3z identity.nofile" + E1,
    "-TL a.gca -X h.m3z h.mgh a.gca o.m3z",
):
    r = run("-levels 1 -N 0 -VF v.txt " + l)
    print(l, r["status"], init(r))
    d("pos", r["morph"]["pos"])
    d("orig", r["morph"]["orig"])
    print(
        "   tag",
        r["morph"]["tags"].get(31, b"")[12:90],
        [x for x in r["output"].splitlines() if "orig areas" in x or "invalid" in x],
        sorted(r),
    )
# MAP far from every class
G1 = "-levels 1 -N 1 -FIXED -NONEG -1 -MAX_GRAD 1000 -LL 0 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -A 0 -DT .1 -S 2 -MAP 1 i.mgh m.gca o.m3z"
X = np.indices((64, 64, 64))[0].astype(float)
r = run(
    G1,
    {
        "i.mgh": small.label_small.volume_bytes(60 + X, 3),
        "m.gca": mkgca(lambda *_: [(2, 100.0, 40.0)], lambda *_: [(2, 1.0)]),
    },
)
v = (r["morph"]["pos"] - G)[:, 16, 16, 0] / 0.1
print(
    "one class 100:",
    [
        (int(60 + 2 * i), round(v[i], 4), round((100 - (60 + 2 * i)) / 25, 4))
        for i in range(1, 31, 2)
    ],
)
r = run(
    G1,
    {
        "i.mgh": small.label_small.volume_bytes(60 + X, 3),
        "m.gca": mkgca(
            lambda *_: [(2, 130.0, 40.0), (3, 90.0, 40.0)], lambda *_: [(2, 0.5), (3, 0.5)]
        ),
    },
)
v = (r["morph"]["pos"] - G)[:, 16, 16, 0] / 0.1
print("classes 130, 90:", [(int(60 + 2 * i), round(v[i], 4)) for i in range(1, 31, 2)])
