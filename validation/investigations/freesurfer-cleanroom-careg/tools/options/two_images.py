# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""Two images: the likelihood's energy and direction."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

G = small.label_small.grid(32, 2.0)
X, Y, Z_ = np.indices((64, 64, 64)).astype(float)


def mk2(classes, priors, ni=2, flags=1):
    b = [struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, ni, flags)]
    c = classes
    one = struct.pack(">2i", len(c), 100) + b"".join(struct.pack(f">i{len(k) - 1}f", *k) for k in c)
    b.append(one * 16**3)
    one = struct.pack(">2i", len(priors), 100) + b"".join(struct.pack(">if", *k) for k in priors)
    b.append(one * 32**3)
    b.append(struct.pack(">5i", 0xAB2C, 2, 1, 0, 3))
    b.append(struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    b.append(struct.pack(">3i3f", 64, 64, 64, 1, 1, 1))
    return b"".join(b)


fl = lambda v: small.label_small.volume_bytes(v, 3)
D = "-levels 1 -N 1 -FIXED -NONEG -1 -MAX_GRAD 1000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -A 0 -DT .1 -S 2 "


def go(opt, a, b, cl, pr=[(2, 1.0)]):
    r = run(
        D + opt + " i.mgh j.mgh m.gca o.m3z", {"i.mgh": fl(a), "j.mgh": fl(b), "m.gca": mk2(cl, pr)}
    )
    return (r["morph"]["pos"] - G) / 0.1, init(r), r


a = 80 + X / 4
b = 100 + Y / 2
cl = [(2, 100.0, 130.0, 40.0, 10.0, 60.0)]
g, i, r = go("-LL 1", a, b, cl)
at = (10, 12, 16)
va, vb = a[20, 24, 32], b[20, 24, 32]
print(
    "novar: x",
    g[at].round(4),
    "expected",
    (100 - va) / 25,
    (130 - vb) / 25,
    i,
    ((((100 - a[::2, ::2, ::2]) ** 2 + (130 - b[::2, ::2, ::2]) ** 2) / 25 + 2 * np.log(25)).mean())
    ** 0.5,
)
g, i, r = go("-USEVAR -LL 1", a, b, cl)
C = np.array([[40.0, 10], [10, 60]])
e = np.linalg.inv(C) @ np.array([100 - va, 130 - vb])
d = np.stack([100 - a[::2, ::2, ::2], 130 - b[::2, ::2, ::2]], -1)
print(
    "usevar",
    g[at].round(4),
    "expected",
    e.round(4),
    i,
    ((np.einsum("...i,ij,...j", d, np.linalg.inv(C), d) + np.log(np.linalg.det(C))).mean()) ** 0.5,
)
