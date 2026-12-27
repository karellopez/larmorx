# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-DIST` and `-area`: least squares over candidate directions."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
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
print("largest", np.abs(gd).max(), np.abs(ga).max())
al = [(a - 1, bb - 1, c - 1) for a, bb, c in np.ndindex(3, 3, 3) if (a, bb, c) != (1, 1, 1)]
g = np.zeros_like(p)
for a, bb, c in al:
    v = nb(p, a, bb, c) - p
    d = np.linalg.norm(v, axis=-1, keepdims=True)
    d0 = np.linalg.norm(nb(o, a, bb, c) - o, axis=-1, keepdims=True)
    g += np.nan_to_num((d - d0) * v / d)


def rel(nm, x, y):
    k = (x[inn] * y[inn]).sum() / (y[inn] ** 2).sum()
    print(
        nm,
        "factor",
        round(k, 5),
        "residual",
        np.abs(x[inn] - k * y[inn]).max().round(5),
        "of",
        np.abs(x[inn]).max().round(4),
    )


rel("dist sum26", gd, g)
# area: derivative of sum over nodes of (mean area - a0)^2, and the own node's part alone
a1, a2 = areas(p, np.float64)
ar = np.nanmean([a1, a2], 0)


def cells(w1, w2):
    G = np.zeros_like(p)
    for sgn, a, w in ((1, a1, w1), (-1, a2, w2)):
        I = np.argwhere(~np.isnan(a))
        cc = p[tuple(I.T)]
        E3 = np.eye(3, dtype=int)
        v = [sgn * (p[tuple((I + sgn * e).T)] - cc) for e in E3]
        ww = w[tuple(I.T)][:, None]
        dd = [np.cross(v[1], v[2]), np.cross(v[2], v[0]), np.cross(v[0], v[1])]
        s = 0
        for j, e in enumerate(E3):
            np.add.at(G, tuple((I + sgn * e).T), sgn * ww * dd[j])
            s = s + dd[j]
        np.add.at(G, tuple(I.T), -sgn * ww * s)
    return G


w = np.nan_to_num(ar - a0)
wb = np.where(b, 0, w)
rel("area grad mean", ga, -cells(w, w))
rel("area grad mean inner", ga, -cells(wb, wb))
rel("area each own", ga, -cells(np.nan_to_num(a1 - a0), np.nan_to_num(a2 - a0)))
print("---- area")
E3 = np.eye(3, dtype=int)


def parts(w1, w2):
    out = []
    for sgn, a, w in ((1, a1, w1), (-1, a2, w2)):
        I = np.argwhere(~np.isnan(a))
        cc = p[tuple(I.T)]
        v = [sgn * (p[tuple((I + sgn * e).T)] - cc) for e in E3]
        ww = w[tuple(I.T)][:, None]
        dd = [np.cross(v[1], v[2]), np.cross(v[2], v[0]), np.cross(v[0], v[1])]
        G = np.zeros_like(p)
        G[tuple(I.T)] = -sgn * ww * (dd[0] + dd[1] + dd[2])
        out.append(G)
        for j, e in enumerate(E3):
            G = np.zeros_like(p)
            G[tuple((I + sgn * e).T)] = sgn * ww * dd[j]
            out.append(G)
    return out


def ls(nm, B, x=ga):
    X = np.stack([q[inn].ravel() for q in B], 1)
    y = x[inn].ravel()
    s, _, _, _ = np.linalg.lstsq(X, y, rcond=None)
    print(nm, s.round(4), "residual", np.abs(X @ s - y).max().round(5))


ls("mean area", parts(w, w))
ls("own area", parts(np.nan_to_num(a1 - a0), np.nan_to_num(a2 - a0)))
dl = np.nan_to_num(a1 - a0), np.nan_to_num(a2 - a0)
ls("both", parts(w, w) + parts(*dl))
r = run(D.replace("-A 0", "-A 0") + "-area 2" + E0)
print(
    "weight 2",
    np.abs(((r["morph"]["pos"] - p) / 0.01)[inn] / np.where(ga[inn] == 0, 1, ga[inn])).max(),
)
print("==== more")
six = [(1, 0, 0), (0, 1, 0), (0, 0, 1), (-1, 0, 0), (0, -1, 0), (0, 0, -1)]
W1 = w[..., None]


def V(q):
    v = nb(p, *q) - p
    return v


def U(q):
    v = V(q)
    return np.nan_to_num(v / np.linalg.norm(v, axis=-1, keepdims=True))


def Wn(q):
    return nb(w, *q)[..., None]


ls("own w, vectors", [W1 * V(q) for q in six])
ls("neighbour w, vectors", [Wn(q) * V(q) for q in six])
ls("own w, units", [W1 * U(q) for q in six])
ls("neighbour w units", [Wn(q) * U(q) for q in six])
C = lambda a, bb: np.cross(V(a), V(bb))
nxt = [C(six[1], six[2]), C(six[2], six[0]), C(six[0], six[1])]
prv = [C(six[4], six[5]), C(six[5], six[3]), C(six[3], six[4])]
ls("own crosses", [W1 * c for c in nxt + prv])


# neighbours' crosses, at the neighbour
def at(q, f):
    return np.stack([nb(f[..., k], *q) for k in range(3)], -1)


B = []
for k in range(3):
    B.append(Wn(six[k + 3]) * at(six[k + 3], nxt[k]))
    B.append(Wn(six[k]) * at(six[k], prv[k]))
ls("neighbours' crosses", B)
ls("own and neighbours", [W1 * c for c in nxt + prv] + B)
un = lambda c: np.nan_to_num(c / np.linalg.norm(c, axis=-1, keepdims=True))
B2 = []
for k in range(3):
    B2.append(Wn(six[k + 3]) * un(at(six[k + 3], nxt[k])))
    B2.append(Wn(six[k]) * un(at(six[k], prv[k])))
ls("unit crosses", [W1 * un(c) for c in nxt + prv] + B2)
print("#### 3")


def wat(q, f):
    return nb(f, *q)[..., None]


def basis(f1, f2):
    B = []
    for k in range(3):
        B.append(wat(six[k + 3], f1) * un(at(six[k + 3], nxt[k])))
        B.append(wat(six[k], f2) * un(at(six[k], prv[k])))
    return B


ls("mean w", basis(w, w))
ls("own cell w", basis(*dl))
ls("both", basis(w, w) + basis(*dl))


# which of the neighbour's two crosses: also the other side's
def basis2(f):
    B = []
    for k in range(3):
        B.append(wat(six[k + 3], f) * un(at(six[k + 3], prv[k])))
        B.append(wat(six[k], f) * un(at(six[k], nxt[k])))
    return B


ls("other side too", basis(w, w) + basis2(w))
t = np.nan_to_num(w)
X = np.stack([q[inn].ravel() for q in basis(w, w)], 1)
k = np.array([-1, 1, -1, 1, -1, 1.0])
e = np.abs(X @ k - ga[inn].ravel())
print("with +-1: residual", e.max(), "quantiles", np.quantile(e, [0.5, 0.9, 0.99]).round(5))
j = e.reshape(-1, 3).max(1)
I = np.argwhere(inn)[np.argsort(-j)[:5]]
print(I.tolist(), [w[tuple(i)].round(2) for i in I])
X2 = np.stack([q[inn].ravel() for q in basis2(w)], 1)
d2 = ga[inn].ravel() - X @ k
s, _, _, _ = np.linalg.lstsq(X2, d2, rcond=None)
print("rest on the other side", s.round(3), np.abs(X2 @ s - d2).max())
print("@@@@ 4")
cen = lambda k: nb(p, *six[k]) - nb(p, *six[k + 3])
opts = {
    "next": [V(six[k]) for k in range(3)],
    "prev": [-V(six[k + 3]) for k in range(3)],
    "central": [cen(k) for k in range(3)],
}


def normals(E_):
    return [un(np.cross(E_[1], E_[2])), un(np.cross(E_[2], E_[0])), un(np.cross(E_[0], E_[1]))]


import itertools

Y = ga[inn].ravel()
for wh in ("at q", "at p"):
    for a, bb in itertools.product(opts, opts):
        na, nbb = normals(opts[a]), normals(opts[bb])
        t = 0
        for k in range(3):
            f = (lambda q, n: at(q, n)) if wh == "at q" else (lambda q, n: n)
            t = t - wat(six[k + 3], w) * f(six[k + 3], na[k]) + wat(six[k], w) * f(six[k], nbb[k])
        e = np.abs(t[inn].ravel() - Y)
        print(wh, "previous:", a, "next:", bb, e.max().round(4), np.median(e).round(4))
print("%%%% 5")
main = 0
for k in range(3):
    main = (
        main
        - wat(six[k + 3], w) * un(at(six[k + 3], nxt[k]))
        + wat(six[k], w) * un(at(six[k], prv[k]))
    )
R = ga - main
s1 = nxt[0] + nxt[1] + nxt[2]
s2 = prv[0] + prv[1] + prv[2]
u1 = un(nxt[0]) + un(nxt[1]) + un(nxt[2])
u2 = un(prv[0]) + un(prv[1]) + un(prv[2])
ls("sum crosses", [W1 * s1, W1 * s2], R)
ls("unit of sums", [W1 * un(s1), W1 * un(s2)], R)
ls("sum of units", [W1 * u1, W1 * u2], R)
ls("unit of sum of units", [W1 * un(u1), W1 * un(u2)], R)
ls("s1-s2", [W1 * (s1 - s2)], R)
ls("unit(s1-s2)", [W1 * un(s1 - s2)], R)
ls(
    "own cells' w",
    [
        dl[0][..., None] * u1,
        dl[1][..., None] * u2,
        dl[0][..., None] * un(s1),
        dl[1][..., None] * un(s2),
    ],
    R,
)
c = np.corrcoef(np.linalg.norm(R[inn], axis=-1), np.abs(w[inn]))[0, 1]
print("size against own w", c)
for q in six:
    print(
        q,
        np.corrcoef(np.linalg.norm(R[inn], axis=-1), np.abs(nb(w, *q)[inn]))[0, 1].round(3),
        end=" ",
    )
