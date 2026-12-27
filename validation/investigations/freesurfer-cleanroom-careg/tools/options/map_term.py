# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-MAP`: energy and direction."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

G = small.label_small.grid(32, 2.0)
X, Y, _ = np.indices((64, 64, 64)).astype(float)
G1 = "-levels 1 -N 1 -FIXED -NONEG -1 -MAX_GRAD 1000 -LL 0 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -A 0 -DT .1 -S 2 -MAP 1 i.mgh m.gca o.m3z"
v = np.where(Y < 20, 122 + X / 4, 80 + X / 4)
for nm, cl in (("100", [(2, 100.0, 40.0)]), ("100, 60", [(2, 100.0, 40.0), (3, 60.0, 40.0)])):
    r = run(
        G1,
        {
            "i.mgh": small.label_small.volume_bytes(v, 3),
            "m.gca": mkgca(lambda *_: cl, lambda *_: [(l, 0.5) for l, *_ in cl]),
        },
    )
    g = (r["morph"]["pos"] - G) / 0.1
    for y in (5, 20):
        print(
            nm,
            "row",
            y,
            [
                (
                    round(float(v[2 * i, 2 * y, 32]), 2),
                    round(float(g[i, y, 16, 0]), 4),
                    round(float((100 - v[2 * i, 2 * y, 32]) / 25), 4),
                )
                for i in range(2, 30, 3)
            ],
            init(r),
        )
print("== far")
v = np.where(Y < 20, 136 + X / 8, 80 + X / 4)
r = run(
    G1,
    {
        "i.mgh": small.label_small.volume_bytes(v, 3),
        "m.gca": mkgca(lambda *_: [(2, 100.0, 40.0)], lambda *_: [(2, 1.0)]),
    },
)
g = (r["morph"]["pos"] - G) / 0.1
print(
    [
        (
            round(float(v[2 * i, 10, 32]), 2),
            round(float(g[i, 5, 16, 0]), 4),
            "%.3g" % np.exp(-((v[2 * i, 10, 32] - 100) ** 2) / 50 - C0),
        )
        for i in range(10, 24)
    ]
)
