# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-uncompress`: the sizes of its searched steps against ways to find them (none fits: the
search's centre hangs on the longest direction, the specification's §4.12)."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *
import itertools

a0 = 8 * np.linalg.det(IA)
use = ~border()


def sq(w0, c=(14, 16, 16)):
    def f(n):
        i = np.stack(np.meshgrid(*[np.arange(32)] * 3, indexing="ij"), -1)
        r = np.sqrt(((i - np.array(c)) ** 2).sum(-1))
        w = np.clip((6 - r) / 6, 0, 1)[..., None] * w0
        n["pos"] = n["pos"] * (1 - w) + n["pos"][c] * w

    return f


fac = sorted(
    {
        0,
        1,
        0.6,
        0.8,
        1.2,
        1.4,
        4,
        0.25,
        2,
        0.5,
        *[round(a * b, 6) for a in (0.6, 0.8, 1.2, 1.4) for b in (0.6, 0.8, 1.2, 1.4)],
    }
)
T = [0.64 * f for f in fac]
data = []
FN = []
for w0, K, fs in (
    (0.9, 20, 1.084195),
    (0.9, 8, 1.356349),
    (0.9, 40, 0.889555),
    (0.8, 20, 0.890778),
    (0.85, 30, 0.875531),
    (0.95, 12, 1.119295),
):
    raw = edited(sq(w0))
    q = np.frombuffer(gzip.decompress(raw), REC, N, 24)["pos"].reshape(32, 32, 32, 3).astype(float)
    g0 = bgrad(q, a0, K)
    n = np.linalg.norm(g0, axis=-1)
    g = (
        bord(g0 * np.minimum(1, 0.3 / np.maximum(n, 1e-30))[..., None])
        .astype(np.float32)
        .astype(float)
    )
    FN.append((fs, lambda t, q=q, g=g, K=K: (barrier(q + t * g, a0, K, use=use) / N) ** 0.5))
    data.append((fs, np.array([(barrier(q + t * g, a0, K, use=use) / N) ** 0.5 for t in T])))
for fs, R in FN:
    out = []
    for ratio in (2, 3, 1.5, 2.5):
        for start in (0.1 / 2560, 0.1 / 1000, 0.1 / 100, 0.1 / 10, 0.1 / 1024, 1e-4, 1e-5):
            ks = [
                start * ratio**k
                for k in range(0, 60)
                if start * ratio**k < 20 and start * ratio**k > 0.05
            ]
            best = min(ks, key=R)
            for e in ((0.2, 0.4), (0.1, 0.2), (0.25, 0.5)):
                ts = [best, *[best * (1 - a) for a in e], *[best * (1 + a) for a in e]]
                v = vertex(ts, [R(t) for t in ts])
                if abs(v - fs) < 0.0004:
                    out.append((ratio, start, e, round(best, 4), round(v, 6)))
    print(fs, out)
