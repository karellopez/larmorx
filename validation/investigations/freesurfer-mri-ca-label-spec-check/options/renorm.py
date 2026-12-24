# SPDX-License-Identifier: Apache-2.0
"""The renormalisations without alignment: -renormalize_iter and -cross-sequence, by label and by tissue class."""

from __future__ import annotations

import math

import numpy as np
from base import NAMES, Place, density, label_mode
from gca import Atlas, F
from hist import current_peak, fill_holes, highest, next_peak, nint, previous_peak, smooth

INF = (5, 44)
LAT = (4, 43, 5, 44)
UNKNOWN = (0, 255, 190, 191)
GRAY, WHITE, CSF = (3, 42, 11, 50), (2, 41), (4, 43, 24, 122, 14, 15, 72, 555, 505, 215)


def ordered(means, labels):
    """The classes from the smallest mean up (a stable order of equal ones)."""
    return sorted(range(len(labels)), key=lambda i: means[i])


def keep_order(a: Atlas, node, before, after, labels, by_class: bool) -> None:
    first = ordered([float(F(k)) for k in before], labels)
    now = ordered([float(F(k)) for k in after], labels)
    rounds = 0
    i = 0
    while i < len(labels):
        if labels[first[i]] == labels[now[i]]:
            i += 1
            continue
        j = next((k for k in range(len(labels)) if labels[now[k]] == labels[first[i]]), None)
        if j is None:
            i += 1
            continue
        u, w = now[i], now[j]
        if by_class:
            diff = before[u] - before[first[i]]
            avg = (after[u] + after[first[i]]) / 2
            after[u], after[w] = avg + diff / 4, avg - diff / 4
        else:
            q = a.point_of(node)
            pi, pj = float(a.prior(q, labels[u])), float(a.prior(q, labels[w]))
            if abs(pi) < 1.19e-7 and abs(pj) < 1.19e-7:
                break
            lam = pi / (pi + pj)
            dj = (after[w] - after[u]) * lam
            di = (after[u] - after[w]) * (1 - lam)
            if abs(dj) < 1 and abs(di) < 1:
                if abs(dj) > abs(di) and abs(dj) >= 1.19e-7:
                    dj /= abs(dj)
                elif abs(di) >= 1.19e-7:
                    di /= abs(di)
            after[w] -= dj
            after[u] -= di
        # sorted again from the present order
        now = sorted(now, key=lambda k: float(F(after[k])))
        rounds += 1
        if rounds > 10:
            break
        i = 0


def apply(a: Atlas, scales: dict[int, float], frame: int, by_class: bool) -> None:
    for node, nd in a.nodes.items():
        if not nd.classes:
            continue
        labels = [c.label for c in nd.classes]
        before = [float(c.means[frame]) for c in nd.classes]
        after = [b * float(scales.get(one, F(1))) for b, one in zip(before, labels, strict=True)]
        keep_order(a, node, before, after, labels, by_class)
        for c, v in zip(nd.classes, after, strict=True):
            if abs(float(scales.get(c.label, 1))) >= 1.19e-7:
                c.means[frame] = F(v)


def spread(a: Atlas, label: int, frame: int):
    """Four deviations of a label's mean covariance (None without a class)."""
    wt, total = 0.0, F(0)
    k = frame * a.n - frame * (frame - 1) // 2
    nx, ny, nz = a.nodes_shape
    hit = False
    for z in range(nz):
        for y in range(ny):
            for x in range(nx):
                for c in a.nodes[x, y, z].classes:
                    if c.label == label:
                        p = a.node_prior((x, y, z), label)
                        hit = True
                        wt += float(p)
                        total = F(total + F(c.cov[k] * p))
    if not hit:
        return None
    return 4 * math.sqrt(float(F(total * F(1 / wt))))


def bins_of(image: np.ndarray, frame: int):
    lo, hi = F(image[..., frame].min()), F(image[..., frame].max())
    size = F(float(F(hi - lo)) / 255.0)
    if size < 1 and image.dtype.kind in "ui" and image.dtype.itemsize < 4:
        size = F(1)
    return lo, size, [F((i + 1) * size) for i in range(256)]


def by_label(a: Atlas, image: np.ndarray, place: Place, last: int) -> list[str]:
    out = []
    for frame in range(image.shape[3]):
        out.append(f"renormalizing input #{frame}")
        lo, size, bins = bins_of(image, frame)
        scales, modes = {}, {}
        present = {c.label for n in a.nodes.values() for c in n.classes}
        for one in sorted(present):
            mode = label_mode(a, (one,))
            modes[one] = mode
            if one in UNKNOWN or one in INF:
                continue
            nm = NAMES[one].replace("-", "_") if one not in FIX else FIX[one]
            out.append(f"{nm} ({one}): mode = {mode:.2f} +- {spread(a, one, frame):.1f}")
            if abs(mode) < 1.19e-7:
                continue
            h = np.zeros(256, F)
            num = 0
            for q in np.ndindex(a.points_shape):
                p = a.prior(q, one)
                if p < F(0.5):
                    continue
                v = place.voxel(q)
                if v is None:
                    continue
                val = float(image[v][frame])
                if abs(val) < 1.19e-7:
                    continue
                b = min(max(nint((val - float(lo)) / float(size)), 0), 255)
                h[b] = F(h[b] + p)
                num += 1
            if num <= 50:
                continue
            fill_holes(h)
            hs = smooth(h, 1)
            peak, top = bins[highest(h)], bins[highest(hs)]
            scales[one] = F(top / F(mode))
            out.append(
                f"{nm} ({one}): peak at {peak:.2f}, smooth at {top:.2f} ({num} voxels), scaling by {scales[one]:.2f}"
            )
            b = current_peak(hs, nint(float(F(F(mode) - lo)) / float(size)), 11, 0.2)
            if b < 0 or bins[b] <= 0:
                continue
            top = bins[b]
            if num < 200 and hs[b] < 5:
                other = None
                for f in (previous_peak, next_peak):
                    k = f(hs, b, 5)
                    if k >= 0 and float(F(hs[k] / hs[b])) > 0.9:
                        other = k
                        break
                if other is not None:
                    out.append(
                        f"!!!!!!!!!additional peak detected at {bins[other]:.1f} (was {bins[b]:.1f}) - unreliable estimate..."
                    )
                    scales[one] = F(1)
                    continue
            scales[one] = F(top / F(mode))
            if (float(scales[one]) < 0.5 or float(scales[one]) > 1.5) and one not in LAT:
                out.append(f"!!!!!!! rejecting excessive scaling {scales[one]:.2f}")
                scales[one] = F(1)
            out.append(
                f"{nm} ({one}): AFTER PRIOR: peak at {peak:.2f}, smooth at {top:.2f} ({num} voxels), scaling by {scales[one]:.2f}"
            )
            if one > last:
                break
        for one, of in ((5, 4), (44, 43)):
            s = scales.get(of, F(1))
            scales[one] = F(0.25 + 0.75 * float(s))
            m = modes.get(one, 0.0)
            out.append(
                f"{FIX.get(one, NAMES[one])} ({one}): scaling by {scales[one]:.2f} = {F(F(m) * scales[one]):.1f} (based on {s:.2f} for lateral ventricle)"
            )
        apply(a, scales, frame, False)
    return out


FIX = {
    5: "Left_Inf_Lat_Vent",
    44: "Right_Inf_Lat_Vent",
    10: "Left_Thalamus",
    49: "Right_Thalamus",
    24: "CSF",
}


def by_class(a: Atlas, image: np.ndarray, place: Place) -> list[str]:
    out = []
    for frame in range(image.shape[3]):
        out.append(f"renormalizing input #{frame}")
        lo, size, bins = bins_of(image, frame)
        # the likeliest class of each voxel among its node's, once
        seen = []
        for v in np.ndindex(image.shape[:3]):
            q, _inside = place.point(v)
            nd = a.nodes[a.node_of(q)]
            vals = image[v]
            if (
                not _inside
                or not nd.classes
                or (len(nd.classes) == 1 and nd.classes[0].label in UNKNOWN)
            ):
                continue
            val = float(F(vals[frame]))
            if abs(val) < 1.19e-7:
                continue
            best, which = None, None
            for c in nd.classes:
                p = density(a, c, vals) * float(a.prior(q, c.label))
                if best is None or p > best:
                    best, which = p, c.label
            pr = a.prior(q, which)
            if pr >= F(0.5):
                seen.append((which, val, pr))
        scale = {}
        for k, (nm, group) in enumerate((("CSF", CSF), ("GM", GRAY), ("WM", WHITE))):
            scale[k] = F(1)
            mode = label_mode(a, group)
            out.append(f"{nm} ({k}): mode = {mode:.2f}")
            if abs(mode) < 1.19e-7:
                continue
            h = np.zeros(256, F)
            num = 0
            for which, val, pr in seen:
                if which in group:
                    b = min(max(nint((val - float(lo)) / float(size)), 0), 255)
                    h[b] = F(h[b] + pr)
                    num += 1
            if num <= 50:
                continue
            fill_holes(h)
            hs = smooth(h, 1)
            peak, top = bins[highest(h)], bins[highest(hs)]
            scale[k] = F(top / F(mode))
            out.append(
                f"{nm} ({k}): peak at {peak:.2f}, smooth at {top:.2f} ({num} voxels), scaling by {scale[k]:.2f}"
            )
        g, w, f = scale[1], scale[2], scale[0]
        mix = {28: 0.2, 60: 0.2, 10: 0.6, 49: 0.6, 13: 0.6, 52: 0.6, 12: 0.8, 51: 0.8}
        labels = {}
        for one in range(max(c.label for n in a.nodes.values() for c in n.classes) + 1):
            m = label_mode(a, (one,))
            if abs(m) < 1.19e-7:
                continue
            if one in GRAY or one in (17, 53, 18, 54, 26, 58, 8, 6, 47, 45, 40, 1):
                s = g
            elif one in CSF or one in INF:
                s = f
            elif one in WHITE or one in (46, 7, 16):
                s = w
            elif one in mix:
                s = F(mix[one] * float(g) + (1 - mix[one]) * float(w))
            else:
                s = F(1)
            labels[one] = s
            nm = FIX.get(one, NAMES[one].replace("-", "_"))
            out.append(f"{nm} ({one}): scaling by {s:.2f} = {F(F(m) * s):.1f} (was {m:.1f})")
        apply(a, labels, frame, True)
    return out
