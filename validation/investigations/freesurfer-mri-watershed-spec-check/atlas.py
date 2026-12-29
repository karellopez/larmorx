#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""`mri_watershed -atlas` worked out from specs/mri_watershed.md §5.6.4, §5.6.6, §5.7.3, §5.7.4 and §5.8, beside FreeSurfer's own numbers.

Closed to the clean room of `mri_watershed`. `atlas.py search <folder> ...`: the turn of the sphere, the template's fields and their scaling.
`atlas.py passes <neighbours.i32> <folder>=<input volume> ...`: the local values and the two pulls, pass by pass. A folder holds the tables
a printing copy of the program wrote (README.md). FSH: FreeSurfer's folder.
"""

import ctypes
import math
import os
import re
import sys
from pathlib import Path

import nibabel as nb
import numpy as np
from PIL import Image

F = np.float32
G = np.float64
PI = math.pi
FSH = Path(os.environ["FSH"])
_m = ctypes.CDLL("libm.so.6")
_m.atan2f.restype = ctypes.c_float
_m.atan2f.argtypes = [ctypes.c_float] * 2


def atan2f(y, x):  # the C library's
    return np.array(
        [
            _m.atan2f(a, b)
            for a, b in zip(np.broadcast_to(y, x.shape).tolist(), x.tolist(), strict=False)
        ],
        F,
    )


def template():
    im = Image.open(FSH / "average/rigidly_aligned_brain_template.tif")
    out = []
    for f in range(im.n_frames):
        im.seek(f)
        out.append(np.asarray(im).view(F)[::-1].copy())  # the file's last line is the map's row 0
    return out  # [frame][row, column]


TABLE = np.arctan2(np.arange(100001, dtype=G), 100000.0).astype(F)


def table_atan2(y, x):
    ax, ay = np.abs(x), np.abs(y)
    big = ax >= ay
    with np.errstate(all="ignore"):
        q = np.where(big, (F(100000) * ay) / ax, (F(100000) * ax) / ay)
    q = np.where((ax == 0) & (ay == 0), 0, q)
    i = np.nan_to_num(q).astype(np.int64)
    r = np.where(big, TABLE[i], (F(PI / 2) - TABLE[i]).astype(F)).astype(G)
    p = G(F(PI))
    nx, ny = x < 0, y < 0
    r = np.where(nx & ny, r - p, np.where(nx, p - r, np.where(ny, -r, r)))
    return r.astype(F)


def cells(value, n, extent):
    u = ((n * value).astype(F).astype(G) / extent).astype(F)
    lo = np.floor(u)
    hi = np.ceil(u)
    return lo.astype(int), hi.astype(int), (u - lo.astype(F)).astype(F)


def weights(du, dv, P, u0, u1, v0, v1, o0, o1, rows):
    one = F(1)

    def a(u, v):
        return P[v % rows, u]

    t = ((du * dv) * a(u1, v1 + o1) + ((one - du) * dv) * a(u0, v1 + o0)).astype(F)
    t = (t + ((one - du) * (one - dv)) * a(u0, v0 + o0)).astype(F)
    return (t + (du * (one - dv)) * a(u1, v0 + o1)).astype(F)


def sample_b(P, p, R=100.0):
    """mris_register's sampling B; p: float32 positions"""
    rows, cols = P.shape
    x, y, z = [p[:, i].astype(F) for i in range(3)]
    r = np.sqrt(((x * x + y * y).astype(F) + z * z).astype(F).astype(G))
    far = ~(np.abs(r - R) < 1.192092896e-07)  # the root in double of a float sum
    X, Y, Z = [(c * c).astype(F).astype(G) for c in (x, y, z)]
    R = G(R)
    r2 = R * R
    r4 = r2 * r2
    r6 = r2 * r4
    f = X / r6 + Y / r6 + Z / r6
    g = 2 * (X / r4 + Y / r4 + Z / r4)
    h = X / r2 + Y / r2 + Z / r2 - 1
    d = (-g + np.sqrt(g * g - 4 * f * h).astype(F).astype(G)) / (2 * f)
    x, y, z = [
        np.where(far, (c.astype(G) + d * c.astype(G) / r2), c.astype(G)).astype(F)
        for c in (x, y, z)
    ]
    Rf = F(R)
    q = (Rf * Rf - (z * z).astype(F)).astype(F)
    q = np.maximum(q, 0)
    phi = atan2f(np.sqrt(q).astype(F), z)
    u0, u1, du = cells(phi, cols, PI)
    th = table_atan2(y, x)
    th = np.where(th < 0, (th.astype(G) + 2 * PI).astype(F), th)
    th = np.where(th.astype(G) >= 2 * PI, (th.astype(G) - 2 * PI).astype(F), th)
    v0, v1, dv = cells(th, rows, 2 * PI)
    half = rows // 2
    o0 = np.where(u0 >= cols, half, 0)
    o1 = np.where(u1 >= cols, half, 0)
    u0 = np.where(u0 >= cols, cols - (u0 - cols + 1), u0)
    u1 = np.where(u1 >= cols, cols - (u1 - cols + 1), u1)
    v0 = np.where(v0 >= rows, v0 - rows, v0)
    v1 = np.where(v1 >= rows, v1 - rows, v1)
    return weights(du, dv, P, u0, u1, v0, v1, o0, o1, rows)


def sample_a(P, p):
    """mrisp_paint's sampling"""
    rows, cols = P.shape
    q = p.astype(G)
    c = (q.max(0) + q.min(0)) / 2
    r = F(np.sqrt(((q - c) ** 2).sum(1)).sum() / len(q))
    x, y, z = [p[:, i].astype(F) for i in range(3)]
    th = atan2f((y / r).astype(F), (x / r).astype(F))
    th = np.where(th < 0, (th.astype(G) + 2 * PI).astype(F), th)
    d = np.maximum((r * r - (z * z).astype(F)).astype(F), 0)
    phi = atan2f(np.sqrt(d).astype(F), z)
    u0, u1, du = cells(phi, cols, PI)
    v0, v1, dv = cells(th, rows, 2 * PI)
    u0 = np.where(u0 >= cols, cols - (u0 - cols + 1), u0)
    u1 = np.where(u1 >= cols, cols - (u1 - cols + 1), u1)
    v0 = np.where(v0 >= rows, v0 - rows, v0)
    v1 = np.where(v1 >= rows, v1 - rows, v1)
    return weights(du, dv, P, u0, u1, v0, v1, 0, 0, rows)


def error(T, f, p, own):
    m = sample_b(T[f], p).astype(G)
    s = np.sqrt(sample_b(T[f + 1], p).astype(G))
    s = np.where(np.abs(s) < 1.1920928955078125e-07, 4.0, s)
    with np.errstate(all="ignore"):
        z = (own.astype(G) - m) / s
    z = z[np.isfinite(z) & ~(z > G(F(5.3)))]
    q = z * z
    if not len(q):
        return 1000.0, None
    e = float(np.cumsum(q)[-1] / len(q))
    return e, float(np.cumsum(q * q)[-1] / len(q) - e * e)


def turn(p, a, b, g):
    a, b, g = F(a), F(b), F(g)
    sa, sb, sg = [F(math.sin(float(v))) for v in (a, b, g)]
    ca, cb, cg = [F(math.cos(float(v))) for v in (a, b, g)]

    def m(*v):
        return __import__("functools").reduce(lambda s, t: F(s * t), v)

    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    cacb, cacgsb, sasg, cgsa, casbsg = m(ca, cb), m(ca, cg, sb), m(sa, sg), m(cg, sa), m(ca, sb, sg)
    cbsa, cgsasb, casg, cacg, sasbsg = m(cb, sa), m(cg, sa, sb), m(ca, sg), m(ca, cg), m(sa, sb, sg)
    cbcg, cbsg = m(cb, cg), m(cb, sg)
    xp = ((x * cacb + z * F(-cacgsb - sasg)).astype(F) + y * F(cgsa - casbsg)).astype(F)
    yp = ((-x * cbsa + z * F(cgsasb - casg)).astype(F) + y * F(cacg + sasbsg)).astype(F)
    zp = ((z * cbcg + x * sb).astype(F) + y * cbsg).astype(F)
    return np.stack([xp, yp, zp], 1)


def scale(own, mean, var):
    """§5.6.6: the template's mean and variance fields onto the surface's own field"""
    n = len(own)
    o = own.astype(G)

    def tot(v):
        return float(np.cumsum(v)[-1]) if len(v) else 0.0

    mu = tot(o) / n
    v = tot(o * o) / n - mu * mu
    s = math.sqrt(v)
    m = mean.astype(G)
    mu0 = tot(m) / n
    v0 = tot(m * m) / n - mu0 * mu0
    s0 = math.sqrt(v0)
    mean = ((m - mu0) * s / s0 + mu).astype(F)
    var = (var.astype(G) * (v / v0)).astype(F)
    mu0, v0, s0 = mu, v, s
    stop = 0.1
    passes = 0
    while passes < 10 and stop > 0.01:
        passes += 1
        keep = ((own - mean).astype(F).astype(G) ** 2) / var.astype(
            G
        ) < 10.0  # the difference a float
        c = int(keep.sum())
        mu = (1.0 if v == 0 else 0.0) + 0.0
        w = o[keep]
        mu = float(np.cumsum(np.concatenate([[mu], w]))[-1]) / c
        v = float(np.cumsum(np.concatenate([[v], w * w]))[-1]) / c - mu * mu
        s = math.sqrt(v)
        mean = ((mean.astype(G) - mu0) * s / s0 + mu).astype(F)
        var = (var.astype(G) * (v / v0)).astype(F)
        stop = (stop + abs(mu0 - mu) / s) / 2
        mu0, v0, s0 = mu, v, s
    return mean, var, passes, c, mu, s


def average(v, near, times):
    for _ in range(times):
        t = v.copy()
        for j in range(near.shape[1]):
            on = near[:, j] >= 0
            t[on] = (t[on] + v[near[on, j]]).astype(F)
        v = (t / ((near >= 0).sum(1) + 1).astype(F)).astype(F)
    return v


def distances(p):
    """§5.6.2's distance: from the mean of the places (double) to each, a float"""
    q = p.astype(G)
    c = np.array([np.cumsum(q[:, i])[-1] for i in range(3)]) / len(q)
    e = q - c
    return c, np.sqrt(((0 + e[:, 0] ** 2) + e[:, 1] ** 2) + e[:, 2] ** 2)


def weights_of(kept, f, g, e, near, c, grey, lead, at, meanf, wm):
    """§5.7.3: (fluid, grey, weight) of every vertex; lead: (template distance - own) / deviation, None without -atlas; at: the input's values at the vertices"""
    n = len(kept)
    s = np.zeros(n, F)
    k = np.zeros(n, int)
    for j in range(near.shape[1]):
        on = near[:, j] >= 0
        q = near[on, j]
        w = kept[q] == 1
        i = np.nonzero(on)[0][w]
        s[i] = (s[i] + e[q[w]]).astype(F)
        k[i] += 1
    with np.errstate(all="ignore"):
        m = np.where(k > 0, (s / k.astype(F)).astype(F), F(1000))
    good = (kept == 1) & ((np.abs((m - e).astype(F).astype(G)) < 3.0) | (k == 0))
    ff = np.where(good, f, F(c))
    gg = np.where(good, g, F(grey))
    w = np.where(good, np.where(k == 0, F(0.5), F(1)), F(0.2))
    if lead is not None:
        far = ~good & (lead > 0) & (at > float(meanf)) & (at < wm)
        gg = np.where(far, ((at + F(grey).astype(G)) / 2).astype(F), gg)
        w = np.where(far, np.where(lead.astype(G) ** 2 < 1, F(0.5), F(0.25)), w)
    return ff, gg, w, int(far.sum()) if lead is not None else 0


def wa(vals, w, near, k, acc):
    """acc: one accumulator type a column; own product in double, the neighbours' in float"""
    ws = w.astype(G)
    out = [(v.astype(G) * w.astype(G)).astype(A) for v, A in zip(vals, acc, strict=False)]
    for j in range(8):
        on = near[:, j] >= 0
        q = near[on, j]
        for i, v in enumerate(vals):
            p = (v[q] * w[q]).astype(F)
            out[i][on] = (out[i][on] + p.astype(acc[i])).astype(acc[i])
        ws[on] += w[q].astype(G)
    return [(o.astype(G) / ws).astype(F) for o in out], (ws / k).astype(F)


def local_values(x, near):
    """§5.7.4: (fluid, transition, grey) from the first (fluid, grey, weight)"""
    k = (near >= 0).sum(1) + 1
    kf = k.astype(F)
    f, g, w = [x[:, i].astype(F) for i in range(3)]
    for _ in range(2):
        (f, g), w = wa([f, g], w, near, k, [G, G])

    def stat(v):
        s = v.copy()
        sq = (v.astype(G) ** 2).astype(F)
        for j in range(8):
            on = near[:, j] >= 0
            q = near[on, j]
            s[on] = (s[on] + v[q]).astype(F)
            sq[on] = (sq[on].astype(G) + v[q].astype(G) ** 2).astype(F)
        m = (s / kf).astype(F)
        d = np.maximum(((sq / kf).astype(F) - (m * m).astype(F)).astype(F), 0)
        return m, np.clip(np.sqrt(d), 5, 20).astype(F)

    fm, fd = stat(f)
    gm, gd = stat(g)
    for _ in range(5):
        (fm, gm, fd, gd), w = wa([fm, gm, fd, gd], w, near, k, [G, G, F, F])
    t = (
        (fm.astype(G) * gd.astype(G) + gm.astype(G) * fd.astype(G))
        / ((fd + gd).astype(F)).astype(G)
    ).astype(F)
    return np.stack([fm, t, gm], 1)


def trilinear(v, p, m):
    q = np.stack(
        [((m[i, 0] * p[:, 0] + m[i, 1] * p[:, 1]) + m[i, 2] * p[:, 2]) + m[i, 3] for i in range(3)],
        1,
    ).astype(G)
    q = np.clip(q, 0, np.array(v.shape) - 1)
    a = np.floor(q).astype(int)
    b = np.minimum(a + 1, np.array(v.shape) - 1)
    d = q - a
    r = 0
    for i in (0, 1):
        for j in (0, 1):
            for k in (0, 1):
                r = (
                    r
                    + (d[:, 0] if i else 1 - d[:, 0])
                    * (d[:, 1] if j else 1 - d[:, 1])
                    * (d[:, 2] if k else 1 - d[:, 2])
                    * v[
                        b[:, 0] if i else a[:, 0],
                        b[:, 1] if j else a[:, 1],
                        b[:, 2] if k else a[:, 2],
                    ]
                )
    return r


def search(d):
    """§5.6.4 and 6 on one folder of tables"""
    T = template()
    t = (d / "lx.txt").read_text().splitlines()
    oc, od = tab(d, "own-curv")[0], tab(d, "own-dist")[0]
    p = oc[:, :3]
    e1, v1 = error(T, 0, p, oc[:, 3])
    e2, v2 = error(T, 3, p, od[:, 3])
    w = next(line for line in t if line.startswith("sse before")).split()
    print(" before: error", (e1 + e2) / 2, "FreeSurfer", w[2], " variance", (v1 + v2) / 2, w[3])
    turns = [
        list(map(float, re.findall(r"[-0-9.e+]+", line.replace("turn", "").replace("sse", ""))))
        for line in t
        if line.startswith("turn")
    ]
    if turns:
        q = p.copy()
        at = 0
        worst = 0
        n = 0
        full = 0
        for R in (32, 16, 8, 4):
            deg = G(F(R * PI / 180))
            step = deg / 4
            best = (sum(error(T, f, q, o[:, 3])[0] for f, o in ((0, oc), (3, od)))) / 2
            angle = (0.0, 0.0, 0.0)
            for i in range(9):
                for j in range(9):
                    for k in range(9):
                        a = (-deg + i * step, -deg + j * step, -deg + k * step)
                        u = turns[at]
                        at += 1
                        assert abs(u[1] - a[0]) + abs(u[2] - a[1]) + abs(u[3] - a[2]) < 1e-12, (
                            u,
                            a,
                        )
                        if (i * 81 + j * 9 + k) % 37 == 0:
                            r = turn(q, *a)
                            e = (error(T, 0, r, oc[:, 3])[0] + error(T, 3, r, od[:, 3])[0]) / 2
                            worst = max(worst, abs(e - u[4]) / u[4])
                            n += 1
                            full += e == u[4]
                        if u[4] < best:
                            best = u[4]
                            angle = a
            print(f"  R {R}: least {best:.4f} at", [round(math.degrees(a), 3) for a in angle])
            if any(abs(a) >= 1.1920928955078125e-07 for a in angle):
                q = turn(q, *angle)
        print(
            "  turns looked at",
            n,
            "errors to the last bit",
            full,
            "largest relative difference",
            worst,
            "; positions other",
            off(q, tab(d, "turned")[0]),
        )
        p = q
    f = [sample_a(T[k], p) for k in (0, 1, 3, 4)]
    ft = tab(d, "template")[0]
    print(
        " template fields other",
        [off(f[k], ft[:, k]) for k in range(4)],
        "largest",
        max(float(np.abs(f[k] - ft[:, k]).max()) for k in range(4)),
    )
    so, sd = tab(d, "scale-own-curv"), tab(d, "scale-own-dist")
    notes = [line for line in t if line.startswith("scale ")]
    m1 = scale(so[0][:, 3], ft[:, 0], ft[:, 1])
    m2 = scale(sd[0][:, 3], ft[:, 2], ft[:, 3])
    fs = tab(d, "scaled")[0]
    print(
        " scaled fields other",
        [off(a, fs[:, k]) for k, a in enumerate((m1[0], m1[1], m2[0], m2[1]))],
        m1[2:],
        m2[2:],
        notes[:2],
    )


def passes(d, vol, near):
    """§5.7.3, §5.7.4 and §5.8's pulls on one folder of tables and the input volume"""
    t = (d / "lx.txt").read_text().splitlines()
    im = nb.load(vol)
    v = np.asarray(im.dataobj).astype(G)
    inv = np.linalg.inv(im.affine).astype(F)
    f = [c.copy() for c in tab(d, "scaled")[0].T]
    raw = tab(d, "local-raw")
    lin = tab(d, "localin")
    lout = tab(d, "localout")
    words = [
        re.findall(r" (-?(?:nan|[0-9][-0-9.e+]*))", line)
        for line in t
        if line.startswith("local missing")
    ]
    wm = float(
        re.search(r"wm_int (\d+)", next(line for line in t if line.startswith("state"))).group(1)
    )
    sc, sd = tab(d, "scale-own-curv")[1:], tab(d, "scale-own-dist")[1:]
    fin, pull, out, parts = (
        tab(d, "fit-in"),
        tab(d, "fit-pull"),
        tab(d, "fit-out"),
        tab(d, "fit-parts"),
    )
    its = [0, 1, 2, *list(range(11, 400, 10))]
    ti = dict(zip(its, range(len(fin)), strict=False))

    def local(i):
        r = raw[i]
        miss, mf, mg, c, g = [float(x) for x in words[i]]
        p = r[:, 8:11]
        n = len(r)
        marked = r[:, 0].astype(int)
        own = average(distances(p)[1].astype(F), near, 20)
        dev = np.sqrt(f[3].astype(G)).astype(F)
        lead = ((f[2] - own).astype(F) / dev).astype(F)
        if miss / n < 0.75:
            c = int((c + mf) / 2)
            g = int((g + mg) / 2)
        a = weights_of(
            marked, r[:, 1], r[:, 2], r[:, 3], near, c, g, lead, trilinear(v, p, inv), mf, wm
        )
        print(
            f"  local values {i}: own distances other",
            off(own, r[:, 7]),
            "leads other",
            off(lead, r[:, 6]),
            "fluid, grey, weight other",
            [off(a[k], lin[i][:, k]) for k in range(3)],
            "averaged",
            [off(local_values(lin[i][:, :3], near)[:, k], lout[i][:, k]) for k in range(3)],
            "largest",
            float(np.abs(a[1] - lin[i][:, 1]).max()),
            "; with the template",
            a[3],
            "c",
            c,
            "g",
            g,
        )

    local(0)
    it = 0
    max(ti)
    for it in range(0, (len(raw) - 1) * 10 + 3):
        if it in ti and ti[it] < len(fin):
            q = fin[ti[it]]
            w = 0.25
            dist = distances(q[:, :3])[1]
            f3 = ((w * 0.25 * (f[2].astype(G) - dist)) / f[3].astype(G)).astype(F)
            f4 = ((-w * 0.0002 * (f[0] - q[:, 6]).astype(F).astype(G)) / f[1].astype(G)).astype(F)
            a3 = average(f3, near, 2)
            x = parts[ti[it]].astype(G)
            xf = parts[ti[it]]
            nrm = q[:, 3:6]
            new = []
            for k in range(3):
                D_ = (
                    (
                        (
                            (x[:, k] * 0.8 + (xf[:, 6] * xf[:, 3 + k]).astype(F).astype(G))
                            + (nrm[:, k] * xf[:, 7]).astype(F).astype(G)
                        )
                        + (nrm[:, k] * a3).astype(F).astype(G)
                    )
                    + (nrm[:, k] * f4).astype(F).astype(G)
                ).astype(F)
                new.append(((F(0.8) * xf[:, 8 + k]).astype(F) + (F(0.9) * D_).astype(F)).astype(F))
            s = np.stack(new, 1)
            L = np.sqrt(
                ((s[:, 0] * s[:, 0] + s[:, 1] * s[:, 1]).astype(F) + s[:, 2] * s[:, 2]).astype(F)
            ).astype(F)
            s = np.where((L.astype(G) > 1.0)[:, None], (s / L[:, None]).astype(F), s)
            e = (q[:, :3] + s).astype(F)
            print(
                f"  pass {it}: distance pull other",
                off(f3, q[:, 7]),
                "averaged",
                off(a3, pull[ti[it]][:, 0]),
                "curvature pull",
                off(f4, q[:, 8]),
                "places after it",
                off(e, out[ti[it]]),
                "largest pulls",
                float(np.abs(a3).max()),
                float(np.abs(f4).max()),
            )
        if it and it % 10 == 0 and it // 10 < len(raw):
            j = it // 10 - 1
            own = average(distances(sd[j][:, :3])[1].astype(F), near, 20)
            print(f"  pass {it}: own distances other", off(own, sd[j][:, 3]), end="")
            f[2], f[3] = scale(sd[j][:, 3], f[2], f[3])[:2]
            f[0], f[1] = scale(sc[j][:, 3], f[0], f[1])[:2]
            print()
            local(it // 10)


def tab(d, pat):
    return [
        np.fromfile(q, F).reshape(-1, int(q.stem.rsplit("-", 1)[1]))
        for q in sorted((d / "dump").glob(f"*-{pat}-*.f32"))
    ]


def off(a, b):
    return int((a != b).sum())


if __name__ == "__main__":
    if sys.argv[1] == "search":
        for d in sys.argv[2:]:
            print("==", Path(d).name)
            search(Path(d))
    else:
        near = np.fromfile(sys.argv[2], "<i4").reshape(10242, -1)
        for d, vol in (a.split("=") for a in sys.argv[3:]):
            print("==", Path(d).name)
            passes(Path(d), vol, near)
