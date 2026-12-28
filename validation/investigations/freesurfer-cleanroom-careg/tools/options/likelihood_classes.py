# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-LIKELIHOOD`: one and two classes, a head, and the ratio against the image's value."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import os
import os
import sys, os

sys.path.insert(0, HERE)
import likelihood_window as li3
from likelihood_window import *

near = lambda q: np.floor(np.asarray(q) + 0.5).astype(int)


def fsk(s, t, kind, vv=None, dt=0.01):
    T = np.eye(4)
    T[:3, 3] = -np.array(t, float)
    l = D.replace("-DT .01", f"-DT {dt}") + f"-S {s} -LL 0 -LIKELIHOOD 1 -T t.lta i.mgh m.gca o.m3z"
    r = run(
        l,
        {
            "i.mgh": small.label_small.volume_bytes(v if vv is None else vv, kind),
            "m.gca": at,
            "t.lta": small.label_small.lta(T).encode(),
        },
    )
    P = G + np.array(t, float)
    return P, (r["morph"]["pos"] - P) / dt * 5


import struct

B = os.environ["CANDIDATE"]


def both(l, X):
    a, b = run(l, X), run(l, X, bin=B)
    return (
        np.abs(a["morph"]["pos"] - b["morph"]["pos"]).max(),
        np.abs(a["morph"]["orig"] - a["morph"]["pos"]).max(),
        init(a),
        init(b),
    )


X = {
    "i.mgh": small.label_small.volume_bytes(v, 3),
    "m.gca": mkgca(lambda *_: [(2, 130.0, 40.0)], lambda *_: [(2, 1.0)]),
}
big = bytearray(X["i.mgh"])
big[30:42] = struct.pack(">3f", 2.0, 1.5, 1.25)
Xb = {**X, "i.mgh": bytes(big)}


L = "-levels 1 -N 1 -FIXED -LABEL 0 -LL 0 -LIKELIHOOD .5 -A 0 -J 0 -SMOOTH 0 -MAX_GRAD 100 -M 0 -NONEG -1 "
h = small.data_of("h.mgh")
one = mkgca(lambda *_: [(2, 70.0, 40.0)], lambda *_: [(2, 1.0)])
two = mkgca(lambda *_: [(2, 70.0, 40.0), (3, 40.0, 90.0)], lambda *_: [(2, 0.6), (3, 0.4)])
lt = small.data_of("h.lta")


def tell(nm, l, X):
    a, b = run(L + l, X), run(L + l, X, bin=B)
    m = np.abs(a["morph"]["pos"] - b["morph"]["pos"]).max(-1)
    print(
        "%-40s" % nm,
        "difference",
        m.max().round(6),
        "moved",
        np.abs(a["morph"]["pos"] - a["morph"]["orig"]).max().round(5),
        "nodes off",
        (m > 1e-5).sum(),
    )


E = " i.mgh m.gca o.m3z"
for nm, i in (("random", X["i.mgh"]), ("head", h)):
    for am, m in (("one class", one), ("two classes", two)):
        tell(f"{nm}, {am}", E, {"i.mgh": i, "m.gca": m})
        tell(f"{nm}, {am}, turned", "-T h.lta" + E, {"i.mgh": i, "m.gca": m})
print("=====")
Xo = {"i.mgh": X["i.mgh"], "m.gca": one}
L2 = L.replace("-DT .05", "") + "-DT .01 -S 1"


def g(l, X, b=None):
    r = run(l + E, X, bin=b)
    return (r["morph"]["pos"] - r["morph"]["orig"] if False else r["morph"]["pos"] - G) / 0.01


f, o = g(L2, Xo), g(L2, Xo, B)
I_ = v[::2, ::2, ::2]
k = np.where(np.abs(o) > 0.02, f / np.where(o == 0, 1, o), np.nan)
for i in [
    (5, 5, 5),
    (6, 7, 8),
    (9, 9, 9),
    (10, 12, 14),
    (15, 15, 15),
    (16, 17, 18),
    (20, 20, 21),
    (22, 11, 13),
]:
    print(i, "I", I_[i], "FS", f[i].round(4), "ours", o[i].round(4))
R = k[1:-1, 1:-1, 1:-1]
Ii = I_[1:-1, 1:-1, 1:-1]
for q in range(60, 120, 6):
    m = Ii == q
    print("I", q, "ratio", np.nanpercentile(R[m], [0, 10, 50, 90, 100]).round(4))
