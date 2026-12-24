# SPDX-License-Identifier: Apache-2.0
"""-sa-aqueduct: the cerebral aqueduct from the fourth ventricle, the brain stem and the third ventricle."""

from __future__ import annotations

import math

import numpy as np


def g6(v: float) -> str:
    return f"{v:g}"


def resample(im: np.ndarray, m: np.ndarray, to: np.ndarray, shape) -> np.ndarray:
    """The nearest voxel, 0 outside."""
    out = np.zeros(shape, im.dtype)
    t = np.linalg.inv(m) @ to
    for v in np.ndindex(shape):
        p = (t @ np.array([*v, 1.0]))[:3]
        q = tuple(math.floor(k + 0.5) for k in p)
        if all(0 <= q[i] < im.shape[i] for i in range(3)):
            out[v] = im[q]
    return out


def upright(m: np.ndarray, shape) -> np.ndarray:
    size = np.sqrt((m[:3, :3] ** 2).sum(0))
    mid = np.array([k / 2 for k in shape])
    c = m[:3, :3] @ mid + m[:3, 3]
    out = np.eye(4)
    out[:3, :3] = np.diag(size)
    out[:3, 3] = c - out[:3, :3] @ mid
    return out


def clusters(mask: np.ndarray) -> list[list[tuple[int, int]]]:
    """By sides, seeds columns outermost, then rows; the largest first (of equal ones the first found)."""
    seen = ~mask
    out = []
    w, h = mask.shape
    for c, r in np.ndindex(w, h):
        if seen[c, r]:
            continue
        got = [(c, r)]
        seen[c, r] = True
        for a, b in got:
            for x, y in ((a - 1, b), (a, b - 1), (a, b + 1), (a + 1, b)):
                if 0 <= x < w and 0 <= y < h and not seen[x, y]:
                    seen[x, y] = True
                    got.append((x, y))
        out.append(got)
    return sorted(out, key=lambda k: -len(k))


def segment(lab: np.ndarray, m: np.ndarray, image: np.ndarray, byte: bool):
    out = ["Changing aseg type from uchar to int"] if byte else []
    code = "".join(
        ("RL", "AP", "SI")[int(np.abs(m[:3, i]).argmax())][
            int(m[int(np.abs(m[:3, i]).argmax()), i] < 0)
        ]
        for i in range(3)
    )
    out.append(f"Orientation {code}")
    up = upright(m, lab.shape)
    a, t = lab.astype(int), image.astype(float)
    if code != "RAS":
        out.append("Reorientating to RAS")
        a, t = resample(a, m, up, lab.shape), resample(t, m, up, lab.shape)
    third = [tuple(int(k) for k in v) for v in np.argwhere(a == 14)]
    fourth = np.argwhere(a == 15)
    n = len(fourth)
    ap = (int(fourth[:, 1].min()), int(fourth[:, 1].max()))
    si = (int(fourth[:, 2].min()), int(fourth[:, 2].max()))
    out += [
        f"nv4 = {n}, AP=({ap[0]},{ap[1]}) SI=({si[0]},{si[1]})",
        f"nv3 {len(third)}",
        f"nbs0 = {int((a == 16).sum())}, t1bmn = 0",
    ]
    aq: list[tuple[int, int, int]] = []
    found, total = 0, 0.0
    for s in range(si[1], si[0] - 1, -1):
        cl = clusters(a[:, :, s] != 16)
        for k in cl[1:]:
            for c, r in k:
                if a[c, r, s] in (15, 16):
                    a[c, r, s] = 540
                    aq.append((c, r, s))
                    found = 1
                    total += t[c, r, s]
        k = 0
        if not found:
            for c, r in np.ndindex(a.shape[:2]):
                if a[c, r, s] == 15:
                    a[c, r, s] = 540
                    k += 1
                    aq.append((c, r, s))
                    total += t[c, r, s]
        out.append(f"s={s} nnotbs={k} nc={len(cl)} aqfound={found} nv4r={k} naqtot={len(aq)}")
        if found and len(cl) <= 1:
            break
    mean = total / len(aq)
    best = None
    for p in aq:
        for q in third:
            d = float(sum((p[i] - q[i]) ** 2 for i in range(3)))
            if best is None or d < best[0]:
                best = (d, p, q)
    d, p, q = best
    d = math.sqrt(d)
    u = [(q[i] - p[i]) / d for i in range(3)]
    out.append(
        f"Aq-V3: {g6(d)}  ({p[0]},{p[1]},{p[2]})  ({q[0]},{q[1]},{q[2]}) ({g6(u[0])},{g6(u[1])},{g6(u[2])}) t1aqmn={g6(mean)} "
    )
    count, more = len(aq), 0
    limit = (0.0 - mean) * 0.9 + mean
    x = 0.0
    while x < d:
        c, r, s = (
            int(math.copysign(math.floor(abs(p[i] + u[i] * x) + 0.5), p[i] + u[i] * x))
            for i in range(3)
        )
        x += d / 100
        if a[c, r, s] != 16:
            continue
        a[c, r, s] = 540
        count += 1
        for ac, ar in ((-1, 0), (0, -1), (0, 0), (0, 1), (1, 0)):
            if a[c + ac, r + ar, s] != 16 or t[c + ac, r + ar, s] > limit:
                continue
            a[c + ac, r + ar, s] = 540
            count += 1
            more += 1
            out.append(f"recode {more} 16 {g6(t[c + ac, r + ar, s])} 0 {g6(mean)} {g6(limit)}")
    if code != "RAS":
        out.append(f"Reorientating back to {code}")
        a = resample(a, up, m, lab.shape)
    size = np.sqrt((m[:3, :3] ** 2).sum(0))
    out.append(
        f"#AQ# Found {count} aqueduct voxels = {g6(count * float(np.prod(size)))} mm3 thresh = 0.9"
    )
    return a, out
