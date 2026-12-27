# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-DIST` and `-area` at the edges of the grid: energies and directions with averages."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

np.set_printoptions(suppress=True, precision=6, linewidth=170)
B = os.environ["CANDIDATE"]
rng = np.random.default_rng(3)
v = 60 + rng.integers(0, 60, size=(64, 64, 64)).astype(float)
X = {
    "i.mgh": small.label_small.volume_bytes(v, 3),
    "m.gca": mkgca(lambda *_: [(2, 130.0, 40.0)], lambda *_: [(2, 1.0)]),
}
E = " i.mgh m.gca o.m3z"
G = small.label_small.grid(32, 2.0)
D0 = "-levels 2 -FIXED -NONEG -1 -MAX_GRAD 1000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -DT .1 -S 0 -MIN_AVGS 0 -A 4 -N 1 -LL .2 "
for t in ("-area 80", "-DIST 100", "-DIST 130", "-area 100"):
    a, b = run(D0 + t + E, X), run(D0 + t + E, X, bin=B)
    x, y = init(a), init(b)
    print(
        t, x, y, "of it", (x[1] ** 2) * 32768 - 530598.330368, (y[1] ** 2) * 32768 - 530598.330368
    )
D0 = "-levels 1 -FIXED -NONEG -1 -MAX_GRAD 1000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -DT .1 -S 0 -LL .5 "
for A_ in (0, 4, 16):
    for t in ("-area .1", "-DIST .1"):
        l = D0 + f"-N 2 -A {A_} -MIN_AVGS {A_} {t}" + E
        a, b = run(l, X)["morph"]["pos"], run(l, X, bin=B)["morph"]["pos"]
        print(A_, t, np.abs(a - b).max())
