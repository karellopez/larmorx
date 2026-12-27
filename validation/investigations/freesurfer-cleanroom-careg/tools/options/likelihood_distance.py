# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-LIKELIHOOD`: the slope is that of the distance to the class's mean over its deviation."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import os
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


v0 = v.copy()
I = [
    (i, j, k) for i in (1, 5, 9, 14, 20, 30) for j in (1, 6, 11, 17, 30) for k in (1, 8, 13, 22, 30)
]


def test(nm, m, mu, sd, s, t=(0, 0, 0)):
    global v
    T = np.eye(4)
    T[:3, 3] = -np.array(t, float)
    P = G + np.array(t, float)
    r = run(
        "-levels 1 -N 1 -FIXED -LABEL 0 -LL 0 -LIKELIHOOD 1 -A 0 -J 0 -SMOOTH 0 -MAX_GRAD 100000 -M 0 -RESET_AVGS -5 -NONEG -1 -DT .01 -S %g -T t.lta"
        % s
        + E,
        {
            "i.mgh": small.label_small.volume_bytes(v0, 3),
            "m.gca": m,
            "t.lta": small.label_small.lta(T).encode(),
        },
    )
    f = (r["morph"]["pos"] - P) / 0.01
    p = np.array([P[i] for i in I])
    fi = np.array([f[i] for i in I])
    R = (int(np.floor(4 * s + 0.5)) + 1) // 2
    c = near(p)
    o = np.zeros((len(I), 3))
    for n in range(len(I)):
        M, Sd = mu(I[n]), sd(I[n])
        li3.v = np.abs(v0 - M) / Sd
        o[n] = -local(np.maximum(c[n : n + 1], R), s, near)[0]
    o[(c + R >= 64).any(1)] = 0
    print(
        nm, s, t, "largest", np.abs(fi).max().round(3), "difference", np.abs(o - fi).max().round(5)
    )
    return fi, o


test("one class", one, lambda i: 70.0, lambda i: 40**0.5, 1.0)
test("one class", one, lambda i: 70.0, lambda i: 40**0.5, 2.0, (0.3, 0.6, 0.1))
test("one class", one, lambda i: 70.0, lambda i: 40**0.5, 0.5)
f, o = test("two classes", two, lambda i: 70.0, lambda i: 40**0.5, 1.0)
vary = mkgca(
    lambda x, y, z: [(2, 60.0 + 3 * ((x + 2 * y + 3 * z) % 9), 20.0 + 5 * ((x + y) % 5))],
    lambda *_: [(2, 1.0)],
)


def cl(i):
    x, y, z = [q // 2 for q in i]
    return 60.0 + 3 * ((x + 2 * y + 3 * z) % 9), 20.0 + 5 * ((x + y) % 5)


f, o = test("varying", vary, lambda i: cl(i)[0], lambda i: cl(i)[1] ** 0.5, 1.0)
print(f[:4], o[:4])
