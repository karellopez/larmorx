# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-DIST` and `-area` in a second step from a linear start: the shares of every node."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

np.set_printoptions(suppress=True, precision=4, linewidth=170)
B = os.environ["CANDIDATE"]
rng = np.random.default_rng(3)
v = 60 + rng.integers(0, 60, size=(64, 64, 64)).astype(float)
X = {
    "i.mgh": small.label_small.volume_bytes(v, 3),
    "m.gca": mkgca(lambda *_: [(2, 130.0, 40.0)], lambda *_: [(2, 1.0)]),
}
E = " i.mgh m.gca o.m3z"
G = small.label_small.grid(32, 2.0)
D0 = "-levels 1 -FIXED -NONEG -1 -MAX_GRAD 1000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -DT .1 -S 0 -A 0 -LL .5 "
p = run(D0 + "-N 1" + E, X)["morph"]["pos"]
L = run(D0 + "-N 2" + E, X)["morph"]["pos"]
O = run(D0 + "-N 2" + E, X, bin=B)["morph"]["pos"]
print("moved", np.abs(p - G).max(), np.abs(L - G).max())
S_ = {}
for t in ("-area .1", "-DIST .1"):
    a, b = (
        run(D0 + "-N 2 " + t + E, X)["morph"]["pos"],
        run(D0 + "-N 2 " + t + E, X, bin=B)["morph"]["pos"],
    )
    f = (a - L) / 0.01
    o = (b - O) / 0.01
    d = np.abs(f - o).max(-1)
    S_[t] = (f, o)
    print(
        t,
        "size",
        np.abs(f).max(),
        "ours",
        np.abs(o).max(),
        "difference",
        d.max(),
        "moved",
        np.abs(a - G).max(),
        "planes",
        [round(float(d[x].max()), 4) for x in (0, 1, 2, 3, 16, 28, 29, 30, 31)],
        "inner",
        d[2:-2, 2:-2, 2:-2].max(),
    )
    for x in (0, 1, 2, 29, 30, 31):
        print(x, "FS", f[x, 10, 10], f[x, 11, 14], "ours", o[x, 10, 10], o[x, 11, 14])
np.savez(
    os.environ.get("WORK", "/tmp") + "/ar7.npz",
    G=G,
    p=p,
    fa=S_["-area .1"][0],
    oa=S_["-area .1"][1],
    fd=S_["-DIST .1"][0],
    od=S_["-DIST .1"][1],
)
