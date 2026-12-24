# SPDX-License-Identifier: Apache-2.0
"""-gsmooth: the atlas smoothed by a Gaussian."""

from __future__ import annotations

import math

import numpy as np
from gca import Atlas, Class, F, Node, Point
from hist import nint

EPS = 1.1920928955078125e-07


def window(at, shape, sigma):
    """The places within the window, x outermost, with their weights (shares of the window inside the grid)."""
    half = math.ceil(3 * float(sigma))
    two = float(F(F(F(2) * sigma) * sigma))
    out = []
    total = 0.0
    for d in np.ndindex(2 * half + 1, 2 * half + 1, 2 * half + 1):
        o = tuple(k - half for k in d)
        q = tuple(at[i] + o[i] for i in range(3))
        if any(q[i] < 0 or q[i] >= shape[i] for i in range(3)):
            continue
        w = math.exp(-float(o[0] ** 2 + o[1] ** 2 + o[2] ** 2) / two)
        if abs(w) < EPS:
            continue
        total += w
        out.append((q, w))
    return [(q, w / total) for q, w in out if abs(w / total) >= EPS]


def smooth_atlas(a: Atlas, sigma: float) -> Atlas:
    tri = a.n * (a.n + 1) // 2
    mrf = not a.flags & 1
    nodes = {}
    for at in a.nodes:
        win = window(at, a.nodes_shape, F(F(sigma) / F(a.sn)))
        labels = sorted({c.label for q, _w in win for c in a.nodes[q].classes if c.training > 0})
        if not labels:
            cov = np.zeros(tri, F)
            cov[0] = 25
            nodes[at] = Node(
                0, [Class(0, np.zeros(a.n, F), cov, [{} for _ in range(6)] if mrf else [], 0)]
            )
            continue
        got = {
            one: Class(
                one, np.zeros(a.n, F), np.zeros(tri, F), [{} for _ in range(6)] if mrf else []
            )
            for one in labels
        }
        if mrf:
            for q, _w in win:
                for c in a.nodes[q].classes:
                    if c.training > 0:
                        for s in range(6):
                            for one in c.sides[s]:
                                got[c.label].sides[s][one] = F(0)
        count = dict.fromkeys(labels, 0.0)
        total = 0.0
        for q, w in win:
            nd = a.nodes[q]
            total += w * nd.training
            for c in nd.classes:
                g = got.get(c.label)
                if g is None:
                    continue
                t = F(c.training)
                for r in range(a.n):
                    g.means[r] = F(float(g.means[r]) + float(F(c.means[r] * t)) * w)
                for r in range(tri):
                    g.cov[r] = F(float(g.cov[r]) + float(F(c.cov[r] * t)) * w)
                count[c.label] += w * c.training
                if mrf:
                    for s in range(6):
                        for one, p in c.sides[s].items():
                            if one in g.sides[s]:
                                g.sides[s][one] = F(float(g.sides[s][one]) + w * float(p))
        for one, g in got.items():
            g.training = max(1, nint(count[one]))
            g.means = np.array([F(float(k) / count[one]) for k in g.means], F)
            g.cov = np.array([F(float(k) / count[one]) for k in g.cov], F)
            g.cov[0] = 25
            for s in g.sides:
                norm = sum(float(s[k]) for k in sorted(s))
                for k in s:
                    s[k] = F(float(s[k]) / norm)
        nodes[at] = Node(nint(total), [got[one] for one in labels])
    points = {}
    for at in a.points:
        win = window(at, a.points_shape, F(F(sigma) / F(a.sp)))
        there = {c.label for c in nodes[a.node_of(at)].classes}
        got: dict[int, F] = {}
        for q, w in win:
            for one, p in zip(a.points[q].labels, a.points[q].priors, strict=True):
                if one in there:
                    got[one] = F(float(got.get(one, F(0))) + w * float(p))
        norm = sum(float(got[one]) for one in sorted(got))
        labels = sorted(got)
        points[at] = Point(
            0, labels or [0], [F(float(got[one]) / norm) for one in labels] or [F(1)]
        )
    a.nodes, a.points = nodes, points
    return a
