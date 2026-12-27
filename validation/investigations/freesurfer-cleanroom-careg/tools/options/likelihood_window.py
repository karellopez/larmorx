# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-LIKELIHOOD`: a window blurred by itself, on random images and at the widths where its size changes."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

np.set_printoptions(suppress=True, precision=5, linewidth=190)
G = small.label_small.grid(32, 2.0)
rng = np.random.default_rng(5)
v = 60 + rng.integers(0, 60, size=(64, 64, 64)).astype(float)
at = mkgca(lambda *_: [(2, 30000.0, 25.0)], lambda *_: [(2, 1.0)])
D = "-levels 1 -N 1 -FIXED -NONEG -1 -MAX_GRAD 100000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -A 0 -DT .01 "


def ker(s, L=60):
    x = np.abs(np.arange(-L, L + 1)).astype(float)
    k = np.where(
        x <= 2 * s,
        np.exp(-x * x / (2 * s * s)),
        np.where(x <= 4 * s, (1 / (16 * np.exp(2))) * (4 - x / s) ** 4, 0),
    )
    k /= k.sum()
    n = np.flatnonzero(k)
    return k[n[0] : n[-1] + 1]


def fs(s, t):
    T = np.eye(4)
    T[:3, 3] = -np.array(t, float)
    r = run(
        D + f"-S {s} -LL 0 -LIKELIHOOD 1 -T t.lta i.mgh m.gca o.m3z",
        {
            "i.mgh": small.label_small.volume_bytes(v, 3),
            "m.gca": at,
            "t.lta": small.label_small.lta(T).encode(),
        },
    )
    P = G + np.array(t, float)
    return P, (r["morph"]["pos"] - P) / 0.01 * 5


def local(P, s, centre, R=None, sample=True):
    """The gradient at each place from a window around it."""
    R = R or (int(np.floor(4 * s + 0.5)) + 1) // 2
    k = ker(s)
    L = len(k) // 2
    out = np.zeros((len(P), 3))
    for n, p in enumerate(P):
        c = centre(p)
        i = [np.clip(np.arange(c[a] - R, c[a] + R + 1), 0, 63) for a in range(3)]
        w = v[np.ix_(*i)]
        for a in range(3):
            q = np.clip(np.arange(2 * R + 1)[:, None] + np.arange(-L, L + 1)[None], 0, 2 * R)
            w = np.moveaxis(np.tensordot(np.moveaxis(w, a, -1)[..., q], k, axes=([-1], [0])), -1, a)
        f = p - c + R
        for a in range(3):

            def smp(q):
                q = np.clip(q, 0, 2 * R)
                b = np.floor(q).astype(int)
                b1 = np.minimum(b + 1, 2 * R)
                u = q - b
                S_ = 0
                for m in np.ndindex(2, 2, 2):
                    S_ += (
                        np.prod([u[j] if m[j] else 1 - u[j] for j in range(3)])
                        * w[tuple(b1[j] if m[j] else b[j] for j in range(3))]
                    )
                return S_

            e = np.eye(3)[a]
            out[n, a] = (smp(f + e) - smp(f - e)) / 2
    return out


if __name__ == "__main__":
    I = [(i, j, k) for i in (5, 9, 14, 20) for j in (6, 11, 17) for k in (8, 13, 22)]
    for s, t in (
        (2.0, (0, 0, 0)),
        (1.0, (0.3, 0, 0)),
        (1.0, (0.6, 0.2, 0.7)),
        (0.62, (0, 0, 0)),
        (0.63, (0, 0, 0)),
        (1.12, (0, 0, 0)),
        (1.13, (0, 0, 0)),
    ):
        P, g = fs(s, t)
        p = np.array([P[i] for i in I])
        f = np.array([g[i] for i in I])
        for nm, c in (
            ("nint", lambda q: np.floor(q + 0.5).astype(int)),
            ("floor", lambda q: np.floor(q).astype(int)),
        ):
            o = local(p, s, c)
            print(
                s,
                t,
                nm,
                "largest",
                np.abs(f).max().round(4),
                "difference",
                np.abs(o - f).max().round(5),
            )
        if np.abs(o - f).max() > 0.01:
            print(f[:3], o[:3])
