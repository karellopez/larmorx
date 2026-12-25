# SPDX-License-Identifier: Apache-2.0
"""-histo-norm: the atlas's labels scaled to the histograms of the most alike acquisition of FreeSurfer's own subjects."""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np
from base import NAMES
from gca import Atlas, F
from hist import highest, nint
from renorm import FIX, apply


def library(path):
    rows = [x for x in Path(path).read_text().splitlines() if x.strip() and not x.startswith("#")]
    ns, nt, nl = (int(rows[k].split("=")[1]) for k in range(3))
    labels = [int(x) for x in rows[3].split()]
    at, subjects = 4, []
    for _ in range(ns):
        f = rows[at].split()
        whole = np.array([F(x) for x in rows[at + 1].split()[:256]], F)
        at += 2
        per = []
        for _l in range(nl):
            per.append(pdf(np.array([F(x) for x in rows[at + 1].split()[:256]], F)))
            at += 2
        subjects.append((f[2], int(f[5]), whole, per))
    return nt, labels, subjects


def pdf(c: np.ndarray) -> np.ndarray:
    total = F(0)
    for v in c:
        total = F(total + v)
    if total > 0:
        c = np.array([F(v / total) for v in c], F)
        c = np.array([F(1.0 / float(F(10) * total)) if abs(float(v)) < 1e-15 else v for v in c], F)
    return c


def image_histogram(im: np.ndarray):
    v = im[..., 0]
    v = v[v >= 1].astype(F)
    lo, hi = F(v.min()), F(v.max())
    size = F(F(hi - lo) / F(255))
    base = F(int(lo)) if im.dtype.kind in "ui" else lo
    c = np.zeros(256, F)
    for x in v:
        c[min(max(nint(F(F(x - base) / size)), 0), 255)] += 1
    return [F(lo + F(F(b) * size)) for b in range(256)], c


def alike(bins, c, whole) -> float:
    s = n1 = n2 = 0.0
    for b in range(256):
        k = int(bins[b])
        c2 = float(whole[k]) if 0 <= k <= 255 else 0.0
        c1 = float(c[b])
        s += c1 * c2
        n1 += c1 * c1
        n2 += c2 * c2
    return s / (
        math.sqrt(n1 if abs(n1) >= 1.19e-7 else 1.0) * math.sqrt(n2 if abs(n2) >= 1.19e-7 else 1.0)
    )


GRID = []
_a = 0.025
while _a <= 4:
    GRID.append(_a)
    _a += 0.01


def pairs(a: float):
    fwd = np.array([nint(b * a) for b in range(256)])
    back = np.array([nint(b / a) for b in range(256)])
    return fwd, back


TABLE = {a: pairs(a) for a in [1.0, *GRID]}


def fit(h1: np.ndarray, h2: np.ndarray) -> float:
    x, y = np.append(h1.astype(float), 0.0), np.append(h2.astype(float), 0.0)

    def corr(a):
        f, b = TABLE[a]
        return sum(
            (x[:256] * y[np.where(f > 255, 256, f)]).tolist()
            + (x[np.where(b > 255, 256, b)] * y[:256]).tolist()
        )

    best, at = corr(1.0), 1.0
    for a in GRID:
        c = corr(a)
        if c > best:
            best, at = c, a
    return float(F(at))


def label_histogram(a: Atlas, label: int) -> np.ndarray:
    h = np.zeros(256, F)
    nx, ny, nz = a.nodes_shape
    for z in range(nz):
        for y in range(ny):
            for x in range(nx):
                for c in a.nodes[x, y, z].classes:
                    if c.label == label:
                        p = a.node_prior((x, y, z), label)
                        if p != 0:
                            b = min(max(nint(c.means[0]), 0), 255)
                            h[b] = F(h[b] + p)
    return h


def run(a: Atlas, im: np.ndarray, path) -> list[str]:
    nt, labels, subjects = library(path)
    out = [f"reading label histos for {len(subjects)} subjects with {len(labels)} labels each"]
    bins, c = image_histogram(im)
    total, count = [0.0] * nt, [0] * nt
    for s, (name, kind, whole, _p) in enumerate(subjects):
        v = alike(bins, c, whole)
        out.append(
            f"type {kind}, subject {name}, ({s}): sim = {v:.6f}"
            if s
            else f"subject {name} ({s}): sim = {v:.6f}"
        )
        if s:
            total[kind] += v
            count[kind] += 1
    best, which = 0.0, 0
    for k in range(nt):
        total[k] /= count[k]
        out.append(f"type {k} ({count[k]} subjects): avg corr = {total[k]:.3f}")
        if total[k] > best:
            best, which = total[k], k
    out += [f"best matching acquisition = {which}", "renormalizing by  histogram matching...."]
    for frame in range(im.shape[3]):
        out.append(f"renormalizing input #{frame}")
    scales = {}
    for j, one in enumerate(labels):
        h = pdf(label_histogram(a, one))
        g = [p[j] for _n, kind, _w, p in subjects if kind == which]
        s = F(0)
        for y in g:
            s = F(s + F(fit(h, y)))
        scales[one] = F(s / F(len(g)))
        k = highest(h)
        if k >= 0:
            out.append(
                f"{FIX.get(one, NAMES[one].replace('-', '_'))}: gca peak = {h[k]:.5f} ({k:.0f}), scaling to {F(F(F(k) * scales[one]) + F(0)):.1f}"
            )
    out.append("saving intensity scales to ca_label.label_intensities.txt")
    for frame in range(im.shape[3]):
        apply(a, scales, frame, False)
    return out
