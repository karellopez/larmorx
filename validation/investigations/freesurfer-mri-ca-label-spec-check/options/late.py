# SPDX-License-Identifier: Apache-2.0
"""``specs/mri_ca_label.md`` §5.4, §5.8, §5.10 to §5.13: the edits by another segmentation, the big ventricles, the hypointensities and
cortex near white matter (``-fcd``), white matter between putamen and cortex, the holes given to the ventricles; each on FreeSurfer's own
labels before the step. ``faithful`` is what the official program does (FS-1427, FS-1428)."""

from __future__ import annotations

import collections
import math

import numpy as np
from base import Place, cov_matrix, logf
from edits import clamp
from gca import Atlas, F

HYPO = (77, 78, 79, 87, 88, 89)
WHITE = (2, 41, 186, 187, 7, 46, 28, 60, 251, 252, 253, 254, 255)
NEAR = {
    n: [d for d in np.ndindex(3, 3, 3) if 0 < sum(abs(k - 1) for k in d) <= n] for n in (1, 2, 3)
}


def without_hypo(a: Atlas) -> None:
    """§5.1, on the atlas."""
    for q in a.points.values():
        at = next((i for i, k in enumerate(q.labels) if k in (77, 78, 79)), None)
        if at is not None:
            q.priors[at] = F(1e-10)
            total = sum(float(r) for r in q.priors)
            q.priors = [F(float(r) / total) for r in q.priors]
    for n in a.nodes.values():
        c = next((c for c in n.classes if c.label in (77, 78, 79)), None)
        if c is not None:
            c.means[:] = F(-10000)


def white_from(a: Atlas, lab: np.ndarray, seg: np.ndarray, p: Place):
    """§5.4: how many labels changed, and the voxels that meet the conditions."""
    n, count, met = lab.shape, 0, np.zeros(lab.shape, bool)
    for z, y, x in np.ndindex(n[2], n[1], n[0]):
        v = (x, y, z)
        if not 5 <= seg[v] <= 199 or lab[v] not in (2, 3, 17, 18, 41, 42, 53, 54):
            continue
        q, inside = p.point(v)
        prior = 0.0  # the last of the two it lists decides
        for k, r in zip(a.points[q].labels, a.points[q].priors, strict=True):
            prior = float(r) if k in (2, 41) else prior
        if not inside or prior < 0.1:
            continue
        side = [0, 0]
        for d in np.ndindex(3, 3, 3):
            o = lab[tuple(clamp(v[i] + d[i] - 1, n[i]) for i in range(3))]
            side[0] += o in (2, 3)
            side[1] += o in (41, 42)
        new = 41 if side[1] > side[0] else 2
        met[v] = True
        count += new != lab[v]
        lab[v] = new
    return count, met


def putamen(lab: np.ndarray, n: int) -> tuple[np.ndarray, int]:
    """§5.11."""
    out, count = lab.copy(), 0
    for v in np.argwhere(np.isin(lab, (12, 51))):
        v = tuple(int(k) for k in v)
        for d in NEAR[n]:
            q = tuple(v[i] + d[i] - 1 for i in range(3))
            if all(0 <= q[i] < lab.shape[i] for i in range(3)) and lab[q] in (3, 42):
                out[v] = 2 if lab[v] == 12 else 41
                count += 1
                break
    return out, count


def from_other(lab: np.ndarray, other: np.ndarray, labels) -> tuple[np.ndarray, int]:
    """§5.12."""
    take = (lab != other) & (np.isin(lab, labels) | np.isin(other, labels))
    return np.where(take, other, lab), int(take.sum())


def holes(lab: np.ndarray, brain: np.ndarray, i: int, m: int, n: int, affine) -> list[str]:
    """§5.13, in place."""
    whole = np.trunc(brain.astype(float))  # cut to a whole number: not 0
    inside = (whole != 0) & (lab == 0)
    mark, sizes = np.zeros(lab.shape, int), [0]
    for v in np.argwhere(inside):
        v = tuple(int(k) for k in v)
        if mark[v]:
            continue
        sizes.append(0)
        todo = collections.deque([v])
        mark[v] = len(sizes) - 1
        while todo:
            q = todo.popleft()
            sizes[-1] += 1
            for d in NEAR[1]:
                r = tuple(q[k] + d[k] - 1 for k in range(3))
                if all(0 <= r[k] < lab.shape[k] for k in range(3)) and inside[r] and not mark[r]:
                    mark[r] = len(sizes) - 1
                    todo.append(r)
    largest = int(np.argmax(sizes[1:])) + 1 if len(sizes) > 1 else 0
    free = (mark > 0) & (mark != largest)
    lines = [f"Fixing vents  niters = {i}  nmax = {m} topo = {n}"]
    for label in (4, 43):
        lines += ["", f"expandSegIndices for segid {label}"]
        step, total = 1, 0
        added_at = []
        while True:
            old = lab.copy()
            add = []
            if step > 1:
                for v in np.argwhere(free & (old == 0)):
                    v = tuple(int(k) for k in v)
                    for d in NEAR[n]:
                        q = tuple(v[k] + d[k] - 1 for k in range(3))
                        if all(0 <= q[k] < lab.shape[k] for k in range(3)) and old[q] == label:
                            add.append(v)
                            break
                for v in add:
                    lab[v] = label
            total += len(add)
            added_at += add
            have = int((lab == label).sum())
            lines.append(f"Iter {step:3d} {have:6d} {len(add) if step > 1 else have:6d} {total:6d}")
            if step == i or (step > 1 and (not add or 0 < m < total)):
                break
            step += 1
        if total:
            at = np.array([sum(v[k] for v in added_at) / total for k in range(3)])
            ras = affine.astype(F)[:3, :3] @ at.astype(F) + affine.astype(F)[:3, 3]
            for name, k in (("CRS", at), ("RAS", ras)):
                lines.append(f"Centriod {name} " + " ".join(f"{x:6.4f}" for x in k))
        lines.append(f"segid {label} niters {i} nmax {m} topo {n}   nc {total:5d} ")
    return lines


def by_priors(a: Atlas, label: int):
    """A label's mean and covariance over the atlas, each class weighted by the prior at the node's own prior point alone."""
    mean, cov, total = np.zeros(a.n), np.zeros((a.n, a.n)), 0.0
    for q, nd in a.nodes.items():
        for c in nd.classes:
            if c.label == label:
                w = float(a.node_prior(q, label))
                mean += w * c.means.astype(float)
                cov += w * cov_matrix(a, c)
                total += w
    return (mean / total, cov / total) if total > 0 else (mean, cov)


def dysplasia(a: Atlas, im: np.ndarray, lab: np.ndarray, p: Place, faithful: bool = True):
    """§5.10, in place: the first line and how many changed in each pass."""
    w0, g0 = (F((by_priors(a, x)[0][0] + by_priors(a, y)[0][0]) / 2) for x, y in ((2, 41), (3, 42)))
    passes = []
    while not passes or passes[-1]:
        count = 0
        for v in np.ndindex(lab.shape):
            o = int(lab[v])
            if o in HYPO:
                side = 80 if o == 77 else 81 if o in (78, 87) else 82
                lab[v] = 81 if faithful else side
                count += 1
                continue
            if o not in WHITE:
                continue
            q, inside = p.point(v)
            gray = 3 if o == 2 else 42
            if not inside or not float(a.prior(q, o)) > float(a.prior(q, gray)):
                continue
            nd, x = a.node_of(q), float(im[v][0])
            cg, cw = (a.cls(nd, 3 if faithful else k) for k in (gray, 2 if gray == 3 else 41))
            g, w = (float(c.means[0]) if c else float(k) for c, k in ((cg, g0), (cw, w0)))
            if 1.3 * abs(x - g) < abs(x - w):
                lab[v] = 81 if o == 2 else 82
                count += 1
        passes.append(count)
    return f"checking for FCDS - global means: WM={w0:.0f}, GM={g0:.0f}", passes


def deep_cortex(im: np.ndarray, lab: np.ndarray, deep: np.ndarray) -> int:
    """§5.9 with ``-surf``, in place: ``deep`` says where either surface lies more than 1.5 mm outwards."""

    def mean(label: int) -> np.ndarray:
        return im[lab == label].astype(float).mean(0) if (lab == label).any() else np.zeros(im.shape[3])  # fmt: skip

    gray, white, hypo = ((mean(a) + mean(b)) / 2 for a, b in ((3, 42), (2, 41), (78, 79)))
    count = 0
    for v in np.argwhere(np.isin(lab, (3, 42)) & deep):
        v = tuple(int(k) for k in v)
        dg, dw, dh = (float(np.sqrt(((im[v].astype(float) - m) ** 2).sum())) for m in (gray, white, hypo))  # fmt: skip
        if dh < dg and dh < dw:
            lab[v] = 78 if lab[v] == 3 else 79
            count += 1
    return count


def log_density(c, x: float, prior) -> float:
    """§4.3 and §4.4 for one input."""
    d = F(F(x) - c.means[0])
    return F(-math.log(math.sqrt(float(c.cov[0]))) - 0.5 * float(F(F(d * d) / c.cov[0])) + logf(prior))  # fmt: skip


def mixtures(a: Atlas, im: np.ndarray, p: Place):
    """The first labelling (§4.4) without and with §5.16, and the voxels whose points' labels all have a class at the node."""
    plain, mixed, sure = np.zeros(im.shape[:3], int), np.zeros(im.shape[:3], int), np.ones(im.shape[:3], bool)  # fmt: skip
    shares = []
    k = 0.0
    while k <= 1.0:  # added up in double: 100 shares, the last below 1
        shares.append(k)
        k += 0.01
    shares = np.array(shares)
    for v in np.ndindex(plain.shape):
        q, inside = p.point(v)
        if not inside:
            continue
        x, nd = float(im[v][0]), a.node_of(q)
        labels, priors = a.points[q].labels, a.points[q].priors
        classes = [a.cls(nd, k) for k in labels]
        if None in classes:
            sure[v] = False
            continue
        best, label = -np.inf, 0
        for k, r, c in zip(labels, priors, classes, strict=True):
            s = log_density(c, x, r)
            if s > best:
                best, label = s, k
        plain[v] = mixed[v] = label
        top, pick = -10000.0, None
        for i in range(len(labels)):
            for j in range(i + 1, len(labels)):
                (m1, c1), (m2, c2) = ((float(classes[t].means[0]), float(classes[t].cov[0])) for t in (i, j))  # fmt: skip
                u, w = shares * m1 + (1 - shares) * m2, shares * c1 + (1 - shares) * c2
                e = np.exp(-0.5 * (u - x) ** 2 / w) / np.sqrt(w)
                e = e * float(priors[i]) ** shares * float(priors[j]) ** (1 - shares) * 0.01
                s = float(F(math.log(e.sum()))) if e.sum() > 0 else -np.inf
                if s > top:
                    top, pick = s, (i, j)
        if pick and top > best and label not in (labels[pick[0]], labels[pick[1]]):
            one, two = (log_density(classes[t], x, priors[t]) for t in pick)
            mixed[v] = labels[pick[0] if one > two else pick[1]]
    return plain, mixed, sure


def big_ventricles(a: Atlas, im: np.ndarray, lab: np.ndarray, faithful: bool = True):
    """§5.8, in place: its two lines' numbers. ``faithful``: a label's variance is the sum of its covariances' first row (FS-2198)."""
    vent = (4, 43, 5, 44)
    stats = {k: by_priors(a, k) for k in {c.label for n in a.nodes.values() for c in n.classes}}
    values = im[..., 0][np.isin(lab, vent)].astype(float)
    mean, sd = values.mean(), math.sqrt(max(values.var(), 0))
    on, added = np.isin(lab, vent), 0
    for _ in range(10):
        near = np.zeros_like(on)
        padded = np.pad(on, 1)
        for d in np.ndindex(3, 3, 3):
            near |= padded[tuple(slice(k, k + s) for k, s in zip(d, on.shape, strict=True))]
        add = []
        for v in np.argwhere(near & ~on & ~np.isin(lab, (0, 14, 24))):
            v = tuple(int(k) for k in v)
            m, c = stats.get(int(lab[v]), (None, None))
            var = 0.0 if m is None else c[0].sum() if faithful else c[0, 0]
            if var <= 0:
                continue
            x = float(im[v][0])
            if abs(x - mean) / sd < 0.5 * abs(x - m[0]) / math.sqrt(var):
                add.append(v)
        for v in add:
            on[v] = True
        added = len(add)
    for v in np.argwhere(on & ~np.isin(lab, vent)):
        v = tuple(int(k) for k in v)
        # coordinates clamped: a voxel at the edge counts more than once
        box = lab[np.ix_(*(np.clip(np.arange(k - 10, k + 11), 0, n - 1) for k, n in zip(v, lab.shape, strict=True)))]  # fmt: skip
        best, most = 0, -1
        for k in (4, 43, 14, 5, 44):
            c = int((box == k).sum())
            if c >= most:
                best, most = k, c
        lab[v] = best
    return mean, sd, added
