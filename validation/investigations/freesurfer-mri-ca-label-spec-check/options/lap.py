# SPDX-License-Identifier: Apache-2.0
"""-f: the second derivative along the gradient (specs/freesurfer-volume.md §55) and its product with the image."""

from __future__ import annotations

import ctypes
import math

import numpy as np
from gca import F
from hist import nint

LIBM = ctypes.CDLL("libm.so.6")
LIBM.tanhf.restype = ctypes.c_float
LIBM.tanhf.argtypes = [ctypes.c_float]


def tanhf(x) -> float:
    return LIBM.tanhf(ctypes.c_float(float(x)))


def derivative2(a: np.ndarray, window: int = 5) -> np.ndarray:
    n = a.shape
    v = a.astype(np.float64)
    out = np.zeros(n, F)

    def at(x, y, z):
        return v[min(max(x, 0), n[0] - 1), min(max(y, 0), n[1] - 1), min(max(z, 0), n[2] - 1)]

    def side(vals):
        s = F(2 * F(vals[0]))
        for k in vals[1:]:
            s = F(s + F(k))
        return s

    def sample(x, y, z):
        x, y, z = float(x), float(y), float(z)
        if (
            nint(x) < 0
            or nint(y) < 0
            or nint(z) < 0
            or nint(x) >= n[0]
            or nint(y) >= n[1]
            or nint(z) >= n[2]
        ):
            return 0.0
        x, y, z = (
            min(max(k, 0.0), n[i] - 1.0) if k < 0 or k >= n[i] else k
            for i, k in enumerate((x, y, z))
        )
        xm, ym, zm = int(x), int(y), int(z)
        dx, dy, dz = x - xm, y - ym, z - zm
        s = 0.0
        for i, wx in ((xm, 1 - dx), (min(xm + 1, n[0] - 1), dx)):
            for j, wy in ((ym, 1 - dy), (min(ym + 1, n[1] - 1), dy)):
                for k, wz in ((zm, 1 - dz), (min(zm + 1, n[2] - 1), dz)):
                    s += wx * wy * wz * v[i, j, k]
        return s

    for x, y, z in np.ndindex(n):
        g = []
        for lo, hi in (
            (
                [at(x - 1, y, z), at(x - 1, y - 1, z), at(x - 1, y + 1, z)],
                [at(x + 1, y, z), at(x + 1, y - 1, z), at(x + 1, y + 1, z)],
            ),
            (
                [at(x - 1, y - 1, z), at(x, y - 1, z), at(x + 1, y - 1, z)],
                [at(x - 1, y + 1, z), at(x, y + 1, z), at(x + 1, y + 1, z)],
            ),
            (
                [at(x - 1, y, z - 1), at(x, y, z - 1), at(x + 1, y, z - 1)],
                [at(x - 1, y, z + 1), at(x, y, z + 1), at(x + 1, y, z + 1)],
            ),
        ):
            g.append(F(F(side(hi) - side(lo)) / F(8)))
        size = F(math.sqrt(float(F(F(F(g[0] * g[0]) + F(g[1] * g[1])) + F(g[2] * g[2])))))
        if abs(size) < 1e-5:
            continue
        g = [F(k / size) for k in g]
        s = F((window - 1) * v[x, y, z])
        for d in range(1, window // 2 + 1):
            for sign in (1, -1):
                p = [F(F(c) + F(F(sign * d) * k)) for c, k in zip((x, y, z), g, strict=True)]
                s = F(float(s) - sample(*p))
        out[x, y, z] = F(s / F(window))
    return out
