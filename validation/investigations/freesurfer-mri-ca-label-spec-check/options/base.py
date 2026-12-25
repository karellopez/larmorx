# SPDX-License-Identifier: Apache-2.0
"""What the options share: the voxel's place in the atlas under a linear transform, the atlas before the labelling
(specs/mri_ca_label.md §4.2), a label's modes and scales, the densities."""

from __future__ import annotations

import ctypes
import math
from pathlib import Path

import nibabel as nib
import numpy as np
from gca import Atlas, F
from hist import highest, nint

LIBM = ctypes.CDLL("libm.so.6")
LIBM.logf.restype = LIBM.logf.argtypes = None
LIBM.logf.restype = ctypes.c_float
LIBM.logf.argtypes = [ctypes.c_float]
NAMES = {}


def logf(x) -> float:
    return LIBM.logf(ctypes.c_float(float(x)))


def volume(path) -> np.ndarray:
    a = np.asarray(nib.load(path).dataobj)
    return a.reshape((*a.shape[:3], -1))


def matrix(path) -> np.ndarray:
    t = Path(path).read_text().splitlines()
    k = next(i for i, x in enumerate(t) if x.split() == ["1", "4", "4"])
    return np.array([[float(x) for x in r.split()] for r in t[k + 1 : k + 5]], F)


class Place:
    """Voxel to prior point and back (linear transforms: every product and sum in single precision)."""

    def __init__(self, a: Atlas, m: np.ndarray, shape) -> None:
        self.a, self.m, self.shape = a, m, shape[:3]
        inv = np.linalg.inv(m.astype(float))
        self.back = inv
        self.q = {}

    def point(self, v):
        """The prior point and whether it lies inside the grid; outside: the nearest one."""
        r = self.q.get(v)
        if r is None:
            p = []
            for i in range(3):
                s = F(
                    F(
                        F(F(self.m[i, 0] * F(v[0])) + F(self.m[i, 1] * F(v[1])))
                        + F(self.m[i, 2] * F(v[2]))
                    )
                    + self.m[i, 3]
                )
                p.append(nint(float(s) / float(self.a.sp)))
            g = self.a.points_shape
            inside = all(0 <= p[i] < g[i] for i in range(3))
            r = (tuple(min(max(p[i], 0), g[i] - 1) for i in range(3)), inside)
            self.q[v] = r
        return r

    def voxel(self, point):
        """A prior point's voxel (None outside: its own place, not the rounded one, decides)."""
        w = np.array([k * float(self.a.sp) for k in point] + [1.0])
        x = [F(k) for k in (self.back @ w)[:3]]
        if any(x[i] < 0 or x[i] > self.shape[i] - 1 for i in range(3)):
            return None
        return tuple(nint(k) for k in x)


def label_mode(a: Atlas, labels) -> float:
    """The highest bin of 256 (whole numbers): every class of the labels adds its prior at its mean, z, y, x order;
    several inputs share the one histogram."""
    h = np.zeros(256, F)
    nx, ny, nz = a.nodes_shape
    for z in range(nz):
        for y in range(ny):
            for x in range(nx):
                for c in a.nodes[x, y, z].classes:
                    if c.label in labels:
                        p = a.node_prior((x, y, z), c.label)
                        if p != 0:
                            for r in range(a.n):
                                h[nint(c.means[r])] = F(h[nint(c.means[r])] + p)
    b = highest(h)
    return float(b) if b >= 0 else 0.0


def smooth_means(a: Atlas, times: int) -> None:
    """§4.2 item 2."""
    for _ in range(times):
        new = {}
        for n, node in a.nodes.items():
            for i, c in enumerate(node.classes):
                if c.label == 0:
                    continue
                for r in range(a.n):
                    top = below = 0.0
                    for d in np.ndindex(3, 3, 3):
                        q = tuple(n[j] + d[j] - 1 for j in range(3))
                        if any(q[j] < 0 or q[j] >= a.nodes_shape[j] for j in range(3)):
                            continue
                        o = a.cls(q, c.label)
                        if o is None:
                            continue
                        p = a.node_prior(q, c.label)
                        top += float(F(p * o.means[r]))
                        below += float(p)
                    if abs(below) >= 1.19e-7:
                        new[n, i, r] = F(top / below)
        for (n, i, r), v in new.items():
            a.nodes[n].classes[i].means[r] = v


def pool(a: Atlas, v: float) -> list[float]:
    """§4.2 item 4 (one variance per input for every label)."""
    out = []
    tri = [r * a.n - r * (r - 1) // 2 for r in range(a.n)]
    need = 2.5 * (a.n * (a.n + 1) / 2 + a.n)
    for r in range(a.n):
        vs = [float(c.cov[tri[r]]) for n in a.nodes.values() for c in n.classes
              if (c.training == 0 and det(a, c) > 1) or c.training * a.n > need]  # fmt: skip
        out.append(sum(vs) / len(vs))
    for n in a.nodes.values():
        for c in n.classes:
            c.cov = np.array([F(F(1 - v) * k) for k in c.cov], F)
            for r in range(a.n):
                c.cov[tri[r]] = F(c.cov[tri[r]] + F(v * out[r]))
    return [math.sqrt(k) for k in out]


def cov_matrix(a: Atlas, c) -> np.ndarray:
    m = np.zeros((a.n, a.n))
    k = 0
    for r in range(a.n):
        for q in range(r, a.n):
            m[r, q] = m[q, r] = float(c.cov[k])
            k += 1
    return m


def det(a: Atlas, c) -> float:
    return float(c.cov[0]) if a.n == 1 else float(np.linalg.det(cov_matrix(a, c)))


def distance2(a: Atlas, c, vals) -> float:
    if a.n == 1:
        d = F(F(vals[0]) - c.means[0])
        return float(F(F(d * d) / c.cov[0]))
    d = np.array([float(c.means[r]) - float(vals[r]) for r in range(a.n)])
    return float(d @ np.linalg.inv(cov_matrix(a, c)) @ d)


def plain2(a: Atlas, c, vals) -> float:
    """The squared Euclidean distance from a class's means."""
    s = 0.0
    for r in range(a.n):
        d = float(F(F(vals[r]) - c.means[r]))
        s += d * d
    return s


def density(a: Atlas, c, vals) -> float:
    return (
        1.0
        / ((2 * math.pi) ** (a.n / 2) * math.sqrt(det(a, c)))
        * math.exp(-0.5 * distance2(a, c, vals))
    )


def names(lut) -> None:
    for x in Path(lut).read_text().splitlines():
        f = x.split()
        if len(f) > 2 and f[0].isdigit():
            NAMES[int(f[0])] = f[1]
