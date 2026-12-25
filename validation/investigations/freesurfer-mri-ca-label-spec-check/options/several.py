# SPDX-License-Identifier: Apache-2.0
"""``specs/mri_ca_label.md`` §4.14 (several inputs): the first labelling, cortex against white matter, the density. Closed (../README.md)."""

from __future__ import annotations

import math
import os
import struct
import subprocess
from pathlib import Path

import numpy as np
from base import Place, logf
from gca import Atlas, F

LAST = 1e-15


def widened(path: Path, out: Path, small: float, second: float = 1) -> None:
    """The two-input atlas with a third input: means 0 to 0.4, variances ``small``; the second's variances times ``second``
    (and then a point with one of a side's cortex and white matter gets the other too, 0.4, where its node has the class)."""
    a, raw = Atlas(path), Path(path).read_bytes()
    b = bytearray(raw[:44])
    struct.pack_into(">i", b, 36, 3)
    for p in np.ndindex(a.nodes_shape):
        node = a.nodes[p]
        b += struct.pack(">2i", len(node.classes), node.training)
        for k, c in enumerate(node.classes):
            m = [*map(float, c.means), 0.1 * ((c.label + sum(p) + k) % 5)]
            v = small * (1 + c.label % 3)
            cov = [float(c.cov[0]), float(c.cov[1]), 0.0, second * float(c.cov[2]), 0.0, v]
            b += struct.pack(">i3f6f", c.label, *m, *cov)
            for side in c.sides:
                b += struct.pack(">i", len(side)) + b"".join(struct.pack(">if", q, float(w)) for q, w in side.items())  # fmt: skip
    for p in np.ndindex(a.points_shape):
        q = a.points[p]
        for g, w in ((2, 3), (3, 2), (41, 42), (42, 41)):
            if second != 1 and g in q.labels and w not in q.labels and a.cls(a.node_of(p), w):
                q.labels, q.priors = [*q.labels, w], [*(F(0.6 * float(x)) for x in q.priors), F(0.4)]  # fmt: skip
                break
        b += struct.pack(">2i", len(q.labels), q.training)
        b += b"".join(struct.pack(">if", x, float(w)) for x, w in zip(q.labels, q.priors, strict=True))  # fmt: skip
    out.write_bytes(bytes(b) + raw[a.tail :])


def with_gradients(path: Path, out: Path) -> None:
    """The one-input atlas asking for the three gradients too: their means small numbers that differ from class to class, their
    variances like those of the gradients in an image."""
    a, raw = Atlas(path), Path(path).read_bytes()
    byte = a.version == 4.0
    lab = (lambda x: bytes([x])) if byte else (lambda x: struct.pack(">i", x))
    b = bytearray(raw[:44])
    struct.pack_into(">2i", b, 36, 4, a.flags | 2 | 4 | 8)
    for p in np.ndindex(a.nodes_shape):
        node = a.nodes[p]
        b += struct.pack(">2i", len(node.classes), node.training)
        for k, c in enumerate(node.classes):
            m = [float(c.means[0]), *(3.0 * ((c.label + sum(p) + k + j) % 5 - 2) for j in range(3))]  # fmt: skip
            cov = [float(c.cov[0]), 0, 0, 0, 150.0, 0, 0, 200.0, 0, 90.0]
            b += lab(c.label) + struct.pack(">4f10f", *m, *cov)
            for side in c.sides:
                b += struct.pack(">i", len(side)) + b"".join(struct.pack(">if", q, float(w)) for q, w in side.items())  # fmt: skip
    for p in np.ndindex(a.points_shape):
        q = a.points[p]
        b += struct.pack(">2i", len(q.labels), q.training)
        b += b"".join(lab(x) + struct.pack(">f", float(w)) for x, w in zip(q.labels, q.priors, strict=True))  # fmt: skip
    out.write_bytes(bytes(b) + raw[a.tail :])


def correlated(path: Path, out: Path) -> None:
    """An atlas of two inputs with each class's covariance between them set to 0.6 of what its variances allow."""
    raw = bytearray(path.read_bytes())
    a = Atlas(str(path))
    at = 44
    byte = a.version == 4.0
    for p in np.ndindex(a.nodes_shape):
        at += 8
        for c in a.nodes[p].classes:
            at += (1 if byte else 4) + 8
            v = F(0.6 * float(c.cov[0]) ** 0.5 * float(c.cov[2]) ** 0.5)
            raw[at + 4 : at + 8] = struct.pack(">f", v)
            at += 12
            for side in c.sides:
                at += 4 + 8 * len(side)
    out.write_bytes(bytes(raw))


def solved(tool: str, folder: Path, rows: list, n: int, plain: bool = False) -> np.ndarray:
    """(distance, determinant) of each (class, values)."""
    b = np.array([[*c.means, *c.cov, *v] for c, v in rows], F)
    given, out = folder / "several.in", folder / "several.out"
    given.write_bytes(struct.pack("<2i", n, len(rows)) + b.tobytes())
    env = os.environ | ({"PLAIN": "1"} if plain else {})
    subprocess.run([tool, str(given), str(out)], check=True, env=env)
    return np.fromfile(out, "<f8").reshape(-1, 2)


def first(a: Atlas, im: np.ndarray, p: Place, tool: str, folder: Path, plain: bool = False) -> tuple[np.ndarray, np.ndarray]:  # fmt: skip
    """§4.4 and which voxels it holds for (their points' labels all have a class at the node)."""
    rows, where = [], []
    shape = im.shape[:3]
    sure = np.ones(shape, bool)
    for v in np.ndindex(shape):
        q, inside = p.point(v)
        if not inside:
            continue
        for k, label in enumerate(a.points[q].labels):
            c = a.cls(a.node_of(q), label)
            if c is None:
                sure[v] = False
                continue
            rows.append((c, im[v]))
            where.append((v, label, a.points[q].priors[k]))
    got = solved(tool, folder, rows, a.n, plain)
    lab, best = np.zeros(shape, int), np.full(shape, -np.inf, F)
    for (v, label, prior), (d, det) in zip(where, got, strict=True):
        s = F(-math.log(math.sqrt(det)) - 0.5 * d + logf(prior))
        if s > best[v]:
            best[v], lab[v] = s, label
    return lab, sure


def euclid(c, v) -> float:
    s = F(0)
    for m, x in zip(c.means, v, strict=True):
        s = F(s + F(F(m - F(x)) * F(m - F(x))))
    return float(F(math.sqrt(float(s))))


def cortex(a: Atlas, im: np.ndarray, lab: np.ndarray, p: Place) -> np.ndarray:
    """§4.7."""
    lab = lab.copy()
    for v in np.argwhere(np.isin(lab, (2, 3, 41, 42))):
        v = tuple(int(k) for k in v)
        q, inside = p.point(v)
        gray, white = (3, 2) if lab[v] in (2, 3) else (42, 41)
        cg, cw = (a.cls(a.node_of(q), x) for x in (gray, white))
        if cg is None or cw is None or not inside:
            continue
        pg, pw = (float(a.prior(q, x)) for x in (gray, white))
        if euclid(cg, im[v]) < euclid(cw, im[v]) and pg > 0 and pw > 0:
            new = gray if pw < 0.9 else lab[v]
        else:
            new = white if pg < 0.9 and pg > 0 and pw > 0 else lab[v]
        if new != lab[v] and new in a.points[q].labels:
            lab[v] = new
    return lab


def likelihood(a: Atlas, im, lab, p: Place, tool: str, folder: Path, plain: bool = False) -> np.ndarray:  # fmt: skip
    out = np.zeros(lab.shape, F)
    where = [v for v in np.ndindex(lab.shape) if a.cls(a.node_of(p.point(v)[0]), int(lab[v]))]
    rows = [(a.cls(a.node_of(p.point(v)[0]), int(lab[v])), im[v]) for v in where]
    for v, (d, det) in zip(where, solved(tool, folder, rows, a.n, plain), strict=True):
        x = (1.0 / (math.pow(2 * math.pi, a.n / 2.0) * math.sqrt(det))) * math.exp(-0.5 * d)
        out[v] = F(-math.log10(1e-10 if abs(x) < LAST else x))
    return out
