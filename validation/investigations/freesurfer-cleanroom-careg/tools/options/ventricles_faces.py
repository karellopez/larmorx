# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""`-bigventricles`: the grid's faces keep their own direction. After one step of the first level the smoothness at the
corners, smoothed over 16384 averages, is 9.9e-6 of the move where the faces do not take their inner neighbour's
direction, and nothing where they do: FreeSurfer's second step shows the 9.9e-6."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from scipy import ndimage
from ventricles import *

SIGMA = np.sqrt(2 * 16384 / np.pi)


def unevenness(d):
    """The mean of a node's 26 neighbours (held inside the grid) less its own."""
    n = np.arange(d.shape[0])
    out = np.zeros_like(d)
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            for c in (-1, 0, 1):
                if a or b or c:
                    out += d[np.ix_(*(np.clip(n + k, 0, len(n) - 1) for k in (a, b, c)))]
    return out / 26 - d


line = "-levels 1 -N 0 -MIN_AVGS 16384 -bigventricles i.mgh m.gca o.m3z"
for who, program in (("FreeSurfer", None), ("candidate", os.environ["CANDIDATE"])):
    r = run(line, files(5, "f"), tag="faces-" + who, bin=program)
    d = r["morph"]["pos"] - small.label_small.grid(32, 2.0)
    q = unevenness(d) / 129
    q = np.stack(
        [ndimage.gaussian_filter(q[..., a], SIGMA, mode="nearest", truncate=3) for a in range(3)],
        -1,
    )
    print(
        who,
        "corner",
        d[0, 0, 0],
        "middle",
        d[16, 16, 16],
        "share",
        q.reshape(-1, 3).mean(0) / d.reshape(-1, 3).mean(0),
    )
