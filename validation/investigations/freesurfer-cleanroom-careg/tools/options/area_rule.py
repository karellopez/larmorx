# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-area`: the rule of the direction."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import os
import os
import sys, os

sys.path.insert(0, HERE)
from trials import *

h = mo(small.label_small.kept() / "h.m3z")
p = h["pos"]
o = h["orig"]
b = border()
Z = "-levels 1 -N 0 -LL 0 -J 0 -SMOOTH 0 -LABEL 0 -L h.m3z identity.nofile "
e = lambda w, l=Z: init(run(l + w + E0))[0] ** 2 * N

ix = np.arange(32)


def nb(q, a, bb, c):
    return q[np.ix_(np.clip(ix + a, 0, 31), np.clip(ix + bb, 0, 31), np.clip(ix + c, 0, 31))]


D = "-levels 1 -N 1 -FIXED -A 0 -DT .01 -NONEG -1 -MAX_GRAD 100000 -M 0 -RESET_AVGS -5 -LL 0 -J 0 -SMOOTH 0 -LABEL 0 -L h.m3z identity.nofile "
a0 = 8 * np.linalg.det(IA)


def go(w):
    r = run(D + w + E0)
    d = (r["morph"]["pos"] - p) / 0.01
    return d


gd, ga = go("-DIST 1"), go("-area 1")
inn = np.zeros((32,) * 3, bool)
inn[3:-3, 3:-3, 3:-3] = True


al = [(a - 1, bb - 1, c - 1) for a, bb, c in np.ndindex(3, 3, 3) if (a, bb, c) != (1, 1, 1)]
g = np.zeros_like(p)
for a, bb, c in al:
    v = nb(p, a, bb, c) - p
    d = np.linalg.norm(v, axis=-1, keepdims=True)
    d0 = np.linalg.norm(nb(o, a, bb, c) - o, axis=-1, keepdims=True)
    g += np.nan_to_num((d - d0) * v / d)
e = np.abs(gd - bord(g)).max(-1)
print("with borders:", e.max())
for k in range(4):
    m = np.zeros((32,) * 3, bool)
    m[k : 32 - k, k : 32 - k, k : 32 - k] = True
    print("from layer", k, e[m].max())
I = np.argwhere(e > 0.01)[:6]
print(
    [(i.tolist(), gd[tuple(i)].round(3).tolist(), bord(g)[tuple(i)].round(3).tolist()) for i in I]
)
print("== variants")


def G(rule):
    g = np.zeros_like(p)
    B = border()
    for a, bb, c in al:
        v = nb(p, a, bb, c) - p
        d = np.linalg.norm(v, axis=-1, keepdims=True)
        d0 = np.linalg.norm(nb(o, a, bb, c) - o, axis=-1, keepdims=True)
        t = np.nan_to_num((d - d0) * v / d)
        q = np.stack(np.meshgrid(ix + a, ix + bb, ix + c, indexing="ij"), -1)
        out = ((q < 0) | (q > 31)).any(-1)
        inv = nb(B.astype(float), a, bb, c) > 0
        g += np.where(rule(inv, out)[..., None], 0, t)
    return g


L1 = np.zeros((32,) * 3, bool)
L1[1:31, 1:31, 1:31] = True
L1[2:30, 2:30, 2:30] = False
for nm, r in (("no invalid neighbours", lambda i, o_: i), ("all", lambda i, o_: i & False)):
    e = np.abs(gd - bord(G(r))).max(-1)
    print(nm, "layer 1", e[L1].max(), "faces", e[border()].max())
# no -L: the affine's placement, a random disturbance cannot be made; two steps of -DIST after a likelihood step
