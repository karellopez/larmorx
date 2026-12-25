# SPDX-License-Identifier: Apache-2.0
"""-wmsa (after the pieces of §4.11): white matter that looks like hypointensity, and three growths."""

from __future__ import annotations

import math

import numpy as np
from base import Place, cov_matrix
from edits import clamp
from gca import Atlas, F

HYPO = (77, 78, 79, 87, 88, 89)


def gaussian(a: Atlas, label: int):
    """The label's mean and covariance over the atlas (prior x node training count, sums in single precision)."""
    m, c, total = np.zeros(a.n, F), np.zeros((a.n, a.n), F), 0.0
    for n, nd in a.nodes.items():
        for k in nd.classes:
            if k.label == label:
                w = float(F(a.node_prior(n, label) * F(nd.training)))
                for r in range(a.n):
                    m[r] = F(float(m[r]) + w * float(k.means[r]))
                s = cov_matrix(a, k)
                for r in range(a.n):
                    for q in range(a.n):
                        c[r, q] = F(c[r, q] + F(s[r, q] * w))
                total += w
    if total > 0:
        for r in range(a.n):
            m[r] = F(float(m[r]) * (1 / total))
            for q in range(a.n):
                c[r, q] = F(float(c[r, q]) * (1 / total))
    return m, c


def near(lab, v, half, label) -> int:
    n = lab.shape
    if half == 1 or half == 2:
        r = range(-half, half + 1)
        return sum(
            lab[clamp(v[0] + i, n[0]), clamp(v[1] + j, n[1]), clamp(v[2] + k, n[2])] == label
            for i in r
            for j in r
            for k in r
        )
    raise ValueError(half)


def plain(m, vals) -> float:
    s = F(0)
    for r in range(len(m)):
        d = F(m[r] - F(vals[r]))
        s = F(s + F(d * d))
    return float(s)


def maha(m, inv, vals) -> float:
    d = np.array([float(F(m[r] - F(vals[r]))) for r in range(len(m))])
    return float(d @ inv @ d)


def likely(m, inv, vals) -> float:
    n = len(m)
    return (
        1
        / ((2 * math.pi) ** (n / 2) * math.sqrt(1 / np.linalg.det(inv)))
        * math.exp(-0.5 * maha(m, inv, vals))
    )


def relabel(a: Atlas, im, src: np.ndarray, place: Place, faithful: bool = True) -> np.ndarray:
    dst = src.copy()
    shape = src.shape

    def chance(v) -> bool:
        q, inside = place.point(v)
        if not inside:
            raise SystemExit("FS-1436")
        pt = a.points[q]
        return any(
            (one in (2, 41) and float(p) > 0.1) or one in HYPO
            for one, p in zip(pt.labels, pt.priors, strict=True)
        )

    for wm, hyp, caud, gm in ((2, 78, 11, 3), (41, 79, 50, 42)):
        mu, _cu = gaussian(a, 0)
        mw, cw = gaussian(a, wm)
        mc, cc = gaussian(a, caud)
        mh, ch = gaussian(a, hyp)
        iw, ih = (
            np.linalg.inv((cc if faithful else cw).astype(float)),
            np.linalg.inv(ch.astype(float)),
        )
        for v in np.ndindex(shape):
            own = int(src[v])
            if own not in (wm, hyp, 0):
                continue
            k = near(src, v, 2, wm) + near(src, v, 2, hyp)
            if own == 0:
                if k < 0.5 * 125 or k + near(src, v, 2, 0) < 0.9 * 125:
                    continue
            elif k < 0.9 * 125:
                continue
            if not chance(v):
                continue
            vals = im[v]
            if own == wm and likely(mh, ih, vals) > likely(mw, iw, vals):
                dw, dh = plain(mw, vals), plain(mh, vals)
                qw, qh = maha(mw, iw, vals), maha(mh, ih, vals)
                if dw > dh and qw > qh:
                    every = all(
                        abs(F(F(vals[r]) - mh[r])) < abs(F(F(vals[r]) - mw[r])) for r in range(a.n)
                    )
                    if every or (2 * dh < dw and 2 * qh < qw):
                        own = hyp
            dst[v] = own
        for _ in range(3):
            old = dst.copy()
            for v in np.ndindex(shape):
                own = int(dst[v])
                if own not in (wm, 0, caud) or near(dst, v, 1, hyp) < 1 or not chance(v):
                    continue
                kw, kh = near(old, v, 2, wm), near(old, v, 2, hyp)
                if (
                    near(old, v, 2, caud) + kw + kh + near(old, v, 2, 0) < 0.9 * 125
                    or near(old, v, 1, gm)
                    or not kw + kh
                ):
                    continue
                vals = im[v]
                mine = mc if own == caud else mw if own == wm else mu
                every = all(
                    abs(F(F(vals[r]) - mh[r])) < abs(F(F(vals[r]) - mine[r])) for r in range(a.n)
                )
                if every or (own == wm and 3 * plain(mh, vals) < plain(mw, vals)):
                    dst[v] = hyp
    return dst
