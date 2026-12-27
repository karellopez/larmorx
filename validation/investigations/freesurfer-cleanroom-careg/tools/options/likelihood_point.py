# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-LIKELIHOOD`: the direction's answer to one bright voxel, which shows the window."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os

sys.path.insert(0, HERE)
from trials import *

np.set_printoptions(suppress=True, precision=5, linewidth=190)
G = small.label_small.grid(32, 2.0)
v = np.full((64, 64, 64), 60.0)
v[:, :, :16] += 2 * np.arange(64)[None, :, None]
C = (32, 32, 40)
v[C] += 1000.0
at = mkgca(lambda *_: [(2, 30000.0, 25.0)], lambda *_: [(2, 1.0)])
D = "-levels 1 -N 1 -FIXED -NONEG -1 -MAX_GRAD 100000 -LABEL 0 -M 0 -RESET_AVGS -5 -J 0 -SMOOTH 0 -A 0 -DT .1 "


def field(ex, bin=None):
    F = np.zeros((64, 64, 64, 3))
    for t in np.ndindex(2, 2, 2):
        T = np.eye(4)
        T[:3, 3] = -np.array(t, float)
        r = run(
            D + ex + " -T t.lta i.mgh m.gca o.m3z",
            {
                "i.mgh": small.label_small.volume_bytes(v, 3),
                "m.gca": at,
                "t.lta": small.label_small.lta(T).encode(),
            },
            bin=bin,
        )
        F[t[0] :: 2, t[1] :: 2, t[2] :: 2] = (
            (r["morph"]["pos"] - (G + np.array(t, float))) / 0.1 * 5
        )
    return F


if __name__ == "__main__":
    for s in (1.0, 0.5, 2.0):
        F = field(f"-S {s} -LL 0 -LIKELIHOOD 1")
        r = range(-7, 8)
        print(
            "S",
            s,
            "gx along x",
            np.array([F[32 + a, 32, 40, 0] for a in r]),
            "\n  gy along y",
            np.array([F[32, 32 + a, 40, 1] for a in r]),
            "\n  gx along x at y+1",
            np.array([F[32 + a, 33, 40, 0] for a in r]),
            "\n  gy along x at y+1",
            np.array([F[32 + a, 33, 40, 1] for a in r]),
        )
        x = np.arange(-40, 41)
        w = np.exp(-(x**2) / (2 * s * s))
        w /= w.sum()
        B = lambda a, b=0: 1000 * w[40] * w[40 + b] * w[a + 40]
        print(
            "  expected  ",
            np.array([(B(a + 1) - B(a - 1)) / 2 for a in r]),
            "\n            ",
            np.array([(B(a + 1, 1) - B(a - 1, 1)) / 2 for a in r]),
        )
        np.save(os.environ.get("WORK", "/tmp") + f"/li2-{s}.npy", F)
