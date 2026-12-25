# SPDX-License-Identifier: Apache-2.0
"""-wmsa_probs, -mri, -write_likelihood: images made from the atlas and the labels."""

from __future__ import annotations

import math

import numpy as np
from base import Place, density
from gca import Atlas, F
from wmsa import HYPO


def hypo(a: Atlas, place: Place, shape) -> np.ndarray:
    out = np.zeros(shape, F)
    for v in np.ndindex(shape):
        q, inside = place.point(v)
        if not inside:
            continue
        p = 0.0
        for c in a.nodes[a.node_of(q)].classes:
            if c.label in HYPO:
                p = float(a.prior(q, c.label))  # the last one of the node's list
        out[v] = F(p)
    return out


def likely_image(a: Atlas, im: np.ndarray) -> np.ndarray:
    """-mri: written over the input, on its grid, without the transform."""
    out = im.copy()
    n = im.shape
    half = [k / 2 for k in n[:3]]
    size = [a.size[i] / 2 for i in range(3)]
    for v in np.ndindex(n[:3]):
        w = [v[i] - half[i] + size[i] for i in range(3)]
        p = []
        for i in range(3):
            x = w[i] / float(a.sp)
            p.append(int(x + 0.5) if x >= 0 else int(x - 0.5))
        g = a.points_shape
        p = [min(p[i], g[i] - 1) for i in range(3)]
        if min(p) < 0:
            out[v] = 0
            continue
        pt = a.points[tuple(p)]
        if not pt.labels:
            continue
        best = max(range(len(pt.labels)), key=lambda k: (float(pt.priors[k]), k))
        c = None
        for k in a.nodes[a.node_of(p)].classes:
            if k.label == pt.labels[best]:
                c = k
        if c is None:
            continue
        for r in range(a.n):
            out[v][r] = np.floor(float(c.means[r]) + 0.5) if im.dtype.kind in "ui" else c.means[r]
    return out


def likelihood(a: Atlas, im, lab, place: Place) -> np.ndarray:
    out = np.zeros(lab.shape, F)
    for v in np.ndindex(lab.shape):
        q, _inside = place.point(v)
        c = a.cls(a.node_of(q), int(lab[v]))
        if c is None:
            continue
        p = density(a, c, im[v])
        out[v] = F(-math.log10(1e-10 if abs(p) < 1e-15 else p))
    return out


#: §5.3's white matter: cerebral (the temporal lobe's too), corpus callosum, ventral DC, cerebellar
WHITE = (2, 41, 186, 187, 28, 60, 7, 46, 251, 252, 253, 254, 255)


def second_input(a: Atlas, im: np.ndarray, place: Place) -> tuple[str, float]:
    """-normpd: the line and the factor of the second input."""
    s = t = 0.0
    n = 0
    for v in np.ndindex(im.shape[:3]):
        q, inside = place.point(v)
        if not inside:
            continue
        pt = a.points[q]
        pairs = zip(pt.labels, pt.priors, strict=True)
        label = next((x for x, r in pairs if x in WHITE and r > 0.5), None)
        c = None if label is None else a.cls(a.node_of(q), label)
        if c is None:
            continue
        n += 1
        s += float(im[v][1])
        t += float(c.means[1])
    k = (t / n) / (s / n)
    return f"mean PD in volume {s / n:.1f}, mean GCA PD {t / n:.1f} - scaling by {k:.3f}", k
