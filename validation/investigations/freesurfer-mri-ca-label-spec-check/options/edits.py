# SPDX-License-Identifier: Apache-2.0
"""The options that edit the labels: -e (cortex and white matter grown), -expand, -wmsa, on FreeSurfer's own labels before each
step. ``faithful`` is what the official program does; without it the corrected form (FS-1431, FS-1432, FS-1435)."""

from __future__ import annotations

import math

import numpy as np
from base import Place, cov_matrix, distance2, plain2
from gca import Atlas, F

FAR = F(1e10)


def clamp(k: int, n: int) -> int:
    return min(max(k, 0), n - 1)


def label_stats(a: Atlas, label: int):
    """A label's mean and mean variance over the atlas, each class weighted by prior x node training count."""
    means = np.zeros(a.n, F)
    var = total = 0.0
    for n, nd in a.nodes.items():
        for c in nd.classes:
            if c.label == label:
                w = float(F(a.node_prior(n, label) * F(nd.training)))
                for r in range(a.n):
                    means[r] = F(float(means[r]) + w * float(c.means[r]))
                var += w * float(np.linalg.det(cov_matrix(a, c)) if a.n > 1 else c.cov[0])
                total += w
    if total > 0:
        means = np.array([F(float(m) / total) for m in means], F)
        var /= total
    return means, float(F(var))


def expand_pallidum(a: Atlas, im, lab: np.ndarray, place: Place, label: int) -> str:
    old, n = lab.copy(), lab.shape
    count = 0
    for z, y, x in np.ndindex(n[2], n[1], n[0]):
        if old[x, y, z] != label:
            continue
        for dz in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    if abs(dx) + abs(dy) + abs(dz) > 1:
                        continue
                    v = (clamp(x + dx, n[0]), clamp(y + dy, n[1]), clamp(z + dz, n[2]))
                    if old[v] not in (2, 41):
                        continue
                    nd = a.node_of(place.point(v)[0])
                    w, g = a.cls(nd, int(old[v])), a.cls(nd, label)
                    if w is None or g is None:
                        continue
                    if (
                        plain2(a, w, im[v]) > plain2(a, g, im[v])
                        and float(a.node_prior(nd, label)) >= 0.01
                    ):
                        count += 1
                        lab[v] = label
    return f"{count} labels changed to "


def expand_cortex(a: Atlas, im, lab: np.ndarray, place: Place, faithful: bool = True):
    n = lab.shape
    total = passes = 0
    while True:
        old = lab.copy()
        count = 0
        for z, y, x in np.ndindex(n[2], n[1], n[0]):
            v = (x, y, z)
            own = int(old[v])
            if own not in (0, 2, 3, 41, 42):
                continue
            mark = own  # the label whose class the voxel is held against
            if own:
                left = own in (2, 3)
            else:
                left = None
                for dz, dy, dx in np.ndindex(3, 3, 3):
                    mark = int(
                        old[
                            clamp(x + dx - 1, n[0]),
                            clamp(y + dy - 1, n[1]),
                            clamp(z + dz - 1, n[2]),
                        ]
                    )
                    if mark in (2, 3, 41, 42):
                        left = mark in (2, 3)
                        break
                if left is None:
                    if not faithful:
                        continue
                    left = True
            wl, gl = (2, 3) if left else (41, 42)
            nd = a.node_of(place.point(v)[0])
            w, g = a.cls(nd, wl), a.cls(nd, gl)
            if w is None or g is None:
                for dz in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        for dx in (-1, 0, 1):
                            if abs(dx) + abs(dy) + abs(dz) > 1:
                                continue
                            u = (clamp(x + dx, n[0]), clamp(y + dy, n[1]), clamp(z + dz, n[2]))
                            mark = int(old[u])
                            if mark in (3, 42) and g is None:
                                gl, g = mark, a.cls(a.node_of(place.point(u)[0]), mark)
                            elif mark in (2, 41) and w is None:
                                wl, w = mark, a.cls(a.node_of(place.point(u)[0]), mark)
            if w is None and g is None:
                continue
            if not faithful:
                mark = own
            vals = im[v]

            def far(c, vals=vals):
                if c is None or math.sqrt(distance2(a, c, vals)) > 1.5:
                    return FAR
                return F(math.sqrt(plain2(a, c, vals)))

            dw, dg = far(w), far(g)
            o = a.cls(nd, mark)
            d = F(math.sqrt(plain2(a, o, vals))) if o is not None else FAR
            d = F(float(d) * 0.75)
            q, inside = place.point(v)
            may = a.points[q].labels if inside else []
            if dw < dg and w is not None:
                if dw < d and wl in may:
                    if faithful or own != wl:
                        count += 1
                    lab[v] = wl
            elif g is not None and dg < d and gl in may:
                count += own != gl
                lab[v] = gl
        total += count
        passes += 1
        if passes > 10 or not count:
            break
    m, s = label_stats(a, 3)
    wm, ws = label_stats(a, 2)
    return [
        f"cortex mean - gray {' '.join(f'{k:.1f}' for k in m)} +- {math.sqrt(s):.1f}, white {' '.join(f'{k:.1f}' for k in wm)} +- {math.sqrt(ws):.1f}",
        f"{total} labels changed to cortex...",
    ], passes


def planes(lab, v, label) -> bool:
    n = lab.shape
    r = range(-2, 3)
    for ax in (1, 0, 2):
        others = [k for k in range(3) if k != ax]
        for s in (-1, 1):
            c = list(v)
            c[ax] = clamp(v[ax] + s, n[ax])
            k = 0
            for i in r:
                for j in r:
                    u = list(c)
                    u[others[0]], u[others[1]] = (
                        clamp(c[others[0]] + i, n[others[0]]),
                        clamp(c[others[1]] + j, n[others[1]]),
                    )
                    k += lab[tuple(u)] == label
            if k >= 12:
                return True
    return False


def expand_ventricle(a: Atlas, im, lab: np.ndarray, place: Place, label: int):
    n = lab.shape
    m, var = label_stats(a, label)
    w = np.argwhere(lab == label)
    lo = [clamp(int(k) - 1, n[i]) for i, k in enumerate(w.min(0))]
    hi = [clamp(int(k) + 1, n[i]) for i, k in enumerate(w.max(0))]
    total = passes = 0
    while True:
        count = 0
        z = lo[2]
        while z <= hi[2]:
            y = lo[1]
            while y <= hi[1]:
                x = lo[0]
                while x <= hi[0]:
                    v = (x, y, z)
                    own = int(lab[v])
                    if own != label and planes(lab, v, label):
                        dv = F(0)
                        for r in range(a.n):
                            t = F(F(im[v][r]) - m[r])
                            dv = F(dv + F(t * t))
                        c = a.cls(a.node_of(place.point(v)[0]), own)
                        d = F(plain2(a, c, im[v])) if c is not None else F(10000)
                        if F(2 * dv) < d:
                            count += 1
                            lab[v] = label
                            for i in range(3):
                                if v[i] <= lo[i]:
                                    lo[i] = clamp(v[i] - 1, n[i])
                                if v[i] >= hi[i]:
                                    hi[i] = clamp(v[i] + 1, n[i])
                    x += 1
                y += 1
            z += 1
        total += count
        passes += 1
        if passes > 30 or not count:
            break
    return [
        f"ventricle intensity = {' '.join(f'{k:.1f}' for k in m)}  +- {math.sqrt(var):.1f}",
        f"{total} labels changed to ",
    ]
