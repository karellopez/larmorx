# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-LIKELIHOOD`: the window moved inside the image near its first faces, none at the last."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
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


B = [
    (i, j, k)
    for i in (1, 2, 3, 15, 29, 30)
    for j in (1, 3, 16, 29, 30)
    for k in (1, 2, 9, 28, 29, 30)
]
for s, t, kind in (
    (2.0, (0, 0, 0), 0),
    (1.0, (0.2, 0.1, 0), 4),
    (4.0, (0, 0, 0), 3),
    (1.0, (-1.5, 0, 0), 3),
    (1.0, (-4, 0, 2), 3),
    (1.0, (4, 0, 3), 3),
    (1.0, (-0.7, -0.6, -9), 3),
    (2.0, (1, 0, -1), 1),
    (0.5, (1, 1, 1), 3),
    (0.5, (1.4, 1.5, 1.6), 3),
):
    P, g = fsk(s, t, kind)
    p = np.array([P[i] for i in B])
    f = np.array([g[i] for i in B])
    R = (int(np.floor(4 * s + 0.5)) + 1) // 2
    c = near(p)
    o = local(np.maximum(c, R), s, near)
    o[(c + R >= 64).any(1)] = 0
    d = np.abs(o - f).max(-1)
    print(
        s,
        t,
        "type",
        kind,
        "largest",
        np.abs(f).max().round(3),
        "difference",
        d.max().round(4),
        [
            (B[q], p[q].tolist(), f[q].round(3).tolist(), o[q].round(3).tolist())
            for q in np.flatnonzero(d > 0.01)
        ][:4],
    )
