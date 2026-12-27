# SPDX-License-Identifier: Apache-2.0
"""The white matter's numbers of ``mri_watershed`` from ``specs/mri_watershed.md`` §3.2, §3.3 and §3.3a alone, beside the lines FreeSurfer prints
(``README.md``): ``white_matter.py <volume>::<standard output of mri_watershed -wat> ...``.
"""

import re
import sys
from pathlib import Path

import nibabel as nib
import numpy as np


def cut(x):
    return int(np.trunc(x))


def div(a, b):
    return int(a / b) if (a < 0) != (b < 0) else abs(a) // abs(b)


def table(v, scale=None, lastmax=None):
    f4 = np.float32
    W, H, D = v.shape
    z = v[2 : W - 2, 2 : H - 2, 2 : D - 2]
    h = np.bincount(z.ravel(), minlength=256).astype(np.int64)
    h[0] = 0
    n = h.sum()
    cum = 0
    k0 = 0
    for k in range(1, 256):
        cum += h[k]
        if cum * 100 <= 99.8 * n:
            k0 = k
    c = div(k0, 10) + 1
    g = np.argwhere(z > c) + 2
    m = len(g)
    X = g.mean(0)
    h2 = h.copy()
    h2[: c + 1] = 0
    cum = np.cumsum(h2)
    Im = max([k for k in range(1, 256) if cum[k] * 100 <= m * 100] or [0])
    v = v.copy()
    a = v[2 : W - 2, 2 : H - 2, 2 : D - 2]
    a[a >= Im] = Im - 1
    g = np.argwhere(a > c) + 2
    rad = np.sqrt((((g - X) ** 2).sum(1)).mean())
    r = int(rad / 2)
    x, y, s = [int(q + 0.5) for q in X]

    def span(p, back, N):
        lo = max(2, p - back - 1)
        hi = min(N - 2, lo + 2 * r)
        return hi - 2 * r

    x0, y0, z0 = span(x, r, W), span(y, 2 * r, H), span(s, r, D)
    e = 2 * r
    q = v[x0 : x0 + e + 2, y0 : y0 + e + 2, z0 : z0 + e + 2].astype(f4)
    tot = sum(
        q[i : i + e, j : j + e, k : k + e] for i in range(3) for j in range(3) for k in range(3)
    )
    mean = (tot / f4(27)).astype(f4)
    var = np.zeros_like(mean)
    for j in range(3):
        for k in range(3):
            for i in range(3):
                d = q[i : i + e, j : j + e, k : k + e] - mean
                var = (var + d * d).astype(f4)
    var = np.where((mean > 2 * c) & (mean < Im - 1), (var / f4(27)).astype(f4), f4(1000))
    b = (mean[1:-1, 1:-1, 1:-1].astype(np.float64) + 0.5).astype(int)
    N = np.bincount(b.ravel(), minlength=256)
    S = np.zeros(256)
    order = b.transpose(2, 1, 0).ravel()
    np.add.at(S, order, var[1:-1, 1:-1, 1:-1].transpose(2, 1, 0).ravel().astype(np.float64))
    with np.errstate(all="ignore"):
        t = np.where(N >= 100, N.astype(float) ** 2 / S, 0)
    if scale is not None:
        t[cut(min(np.float32(lastmax) * np.float32(scale), 256)) :] = 0
    p = int(np.argmax(t))
    lo = 0
    for n in range(p, 0, -1):
        if t[n] >= t[p] / 2:
            lo = n
        else:
            break
    t = np.maximum(0, t - sum(t[:lo]) / lo)
    for n in range(p, 255):
        if t[n] >= t[p] / 2:
            hi = n
        else:
            break
    for n in range(hi, 255):
        if t[n] >= t[hi] / 3:
            mx = n
        else:
            break

    def zero(a, b):
        ks = np.arange(a, b + 1)
        n = len(ks)
        y = np.array([t[k] if k >= 0 else 0 for k in ks])
        A = (n * (ks * y).sum() - y.sum() * ks.sum()) / (n * (ks * ks).sum() - ks.sum() ** 2)
        return -(-(A * ks.sum() - y.sum()) / n) / A

    if p < mx:
        mx = cut(zero(p, mx + 1))
    for n in range(p, 1, -1):
        if t[n] >= t[p] / 2:
            lo = n
        else:
            break
    for n in range(lo, 0, -1):
        if t[n] >= t[lo] / 2:
            mi = n - 1
        else:
            break
    if p > mi:
        mi = div(3 * mi, 2) - div(p, 2)
        mi = cut(max(0, zero(mi, p)))
    with np.errstate(all="ignore"):
        V = sum(cut(N[k] / t[k]) for k in range(lo, hi + 1)) // (hi - lo + 1)
    V = cut(np.sqrt(V))
    mi = div(mi + V, 2)
    if mi <= lo - div(3 * V, 2):
        mi = lo - div(3 * V, 2)
    if abs(p - 110) <= 2 and V < 3 and abs(hi - 110) <= 2:
        mi = min(mi, 110)
        lo = min(lo, 110)
        p = hi = 110
        mx = max(mi, 110)
    if p + V < 80:
        sc = 160 / mx
        if abs(sc - 1) < 0.001:
            return None
        return table(np.minimum(255, sc * v).astype(np.uint16).astype(np.uint8), sc, mx)
    return c, p, V, mi, lo, hi, mx, Im


ok = bad = 0
for vol, log in (a.split("::") for a in sys.argv[1:]):
    s = open(log, errors="replace").read()  # noqa: SIM115
    m = re.search(
        r"Imax=(\d+)\s+CSF=(\d+), WM_intensity=(\d+), WM_VARIANCE=(\d+)\s+WM_MIN=(\d+), WM_HALF_MIN=(\d+), WM_HALF_MAX=(\d+), WM_MAX=(\d+)",
        s,
    )
    if not m:
        continue
    if "T1-weighted MRI image" in s:
        continue
    want = tuple(map(int, m.groups()))
    want = want[1:] + want[:1]
    v = np.asarray(nib.load(vol).dataobj)
    try:
        got = table(v.astype(np.uint8))
    except Exception as e:
        got = repr(e)
    good = got == want
    ok += good
    bad += not good
    if not good:
        print(Path(vol).parent.name or vol, vol[-30:], got, want)
print("same", ok, "other", bad)
