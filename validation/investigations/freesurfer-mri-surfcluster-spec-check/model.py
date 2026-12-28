# SPDX-License-Identifier: Apache-2.0
"""``mri_surfcluster``'s table from ``specs/mri_surfcluster.md`` and ``specs/freesurfer-surfio.md`` §132 alone, beside FreeSurfer's
(``README.md``): ``model.py <scratch folder> <calls drawn at random> <seed>``.
"""

import importlib.util
import math
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer import blackbox as b
from scipy import stats

s = importlib.util.spec_from_file_location(
    "p", Path(__file__).resolve().parents[1] / "freesurfer-mri-surfcluster-probe" / "compare.py"
)
m = importlib.util.module_from_spec(s)
s.loader.exec_module(m)
ws = b.workspace()
root = Path(tempfile.mkdtemp(dir=sys.argv[1]))
d = root / "in"
d.mkdir()
m.make_small(ws, d)
f4 = np.float32


def opts(w):
    o = {}
    i = 0
    two = {"--in"}  # noqa: F841
    flags = {
        "--no-adjust",
        "--centroid",
        "--nofixmni",
        "--sig2p-max",
        "--mask-inv",
        "--clabelinv",
        "--cortex",
        "--use-avg-vertex-area",
        "--no-fix-vertex-area",
        "--no-use-avg-vertex-area",
        "--csdpdf-only",
    }
    while i < len(w):
        k = w[i]
        i += 1
        if k in flags:
            o[k] = 1
            continue
        o.setdefault(k, []).append(w[i])
        i += 1
        if k in ("--in", "--o", "--ocn", "--cwsig") and i < len(w) and not w[i].startswith("--"):
            o[k + "f"] = w[i]
            i += 1
    return o


def csdread(p):
    h = {}
    r = []
    for l in (d / p).read_text().splitlines():  # noqa: E741
        t = l.split()
        if t[0] == "#":
            h[t[1]] = t[2:]
        else:
            r.append((float(t[2]), float(t[3])))
    return float(h["thresh"][0]), float(h["threshsign"][0]), r


def table(w):
    o = opts(w)
    g = lambda k, x=None: o[k][-1] if k in o else x  # noqa: E731
    sub = "a"
    surf = g("--surf", "white")
    xyz, faces, vi = nb.freesurfer.read_geometry(d / f"{sub}/surf/lh.{surf}", read_metadata=True)  # noqa: RUF059
    xyz = xyz.astype(f4)
    n = len(xyz)
    A = np.zeros(n, f4)
    P = xyz.astype(np.float64)
    fa = (
        np.linalg.norm(
            np.cross(P[faces[:, 1]] - P[faces[:, 0]], P[faces[:, 2]] - P[faces[:, 0]]), axis=1
        )
        / 2
    )
    for k in range(3):
        np.add.at(A, faces[:, k], (fa / 3).astype(f4))
    nbr = [[] for _ in range(n)]
    for t in faces:
        for i in range(3):
            for q in (t[(i + 1) % 3], t[(i + 2) % 3]):
                if q not in nbr[t[i]]:
                    nbr[t[i]].append(q)
    v = np.asarray(nb.load(d / g("--in")).dataobj).astype(f4)
    v = v.reshape(-1, v.shape[3] if v.ndim == 4 else 1, order="F")[
        :, int(g("--frame", 0)) if int(g("--frame", 0)) > 0 else 0
    ].copy()
    inside = np.ones(n, bool)
    lab = None
    if "--cortex" in o:
        lab = d / f"{sub}/label/lh.cortex.label"
    if "--clabel" in o:
        lab = d / g("--clabel")
    ids = None
    if lab is not None:
        ids = np.array([int(l.split()[0]) for l in lab.read_text().splitlines()[2:]])  # noqa: E741
    if "--mask" in o:
        q = np.asarray(nb.load(d / g("--mask")).dataobj).ravel(order="F").astype(float)
        ids = np.flatnonzero(np.abs(q) > float(g("--mask-thresh", 0.5)))
    if ids is not None:
        if "--mask-inv" in o or "--clabelinv" in o:
            inside[ids] = False
        else:
            inside[:] = False
            inside[ids] = True
        v[~inside] = 0
    csd = None
    if "--csd" in o:
        R = [csdread(p) for p in o["--csd"]]
        csd = (R[0][0], R[0][1], [x for r in R for x in r[2]])
    sign = (
        {"abs": 0, "pos": 1, "neg": -1}[g("--sign", "abs")]
        if csd is None
        else (1 if csd[1] > 0.5 else -1 if csd[1] < -0.5 else 0)
    )
    th = float(g("--thmin", -1)) if csd is None else csd[0]
    tx = float(g("--thmax", -1))
    fdr = (
        float(g("--fdr", -1))
        if "--fdr" in o
        else 10 ** -float(g("--fdr-log10"))
        if "--fdr-log10" in o
        else -1
    )
    if fdr > 0:
        x = v[inside].astype(float)
        x = x[~((sign == -1) & (x > 0)) & ~((sign == 1) & (x < 0))]
        p = np.sort(10 ** -np.abs(x))
        r = fdr / len(p)
        k = np.flatnonzero(p < r * (np.arange(len(p)) + 1))
        th = -math.log10(p[k[-1]] if len(k) else 0.9 * p[0])
    lo, hi = th, tx
    if sign and "--no-adjust" not in o:
        lo -= math.log10(2)
        hi = hi - math.log10(2) if hi > 0 else hi
    x = v.astype(float)
    y = np.abs(x) if sign == 0 else x * sign
    ok = (y >= lo) & ((y <= hi) if hi > 0 else True) & (np.abs(x) >= lo)
    seed = (y >= lo) & ((y <= hi) if hi > 0 else True)
    num = np.zeros(n, int)
    C = []
    for i in range(n):
        if num[i] or not seed[i]:
            continue
        k = len(C) + 1
        st = [i]
        num[i] = k
        mem = [i]
        while st:
            a = st.pop()
            for q in nbr[a]:
                if not num[q] and ok[q]:
                    num[q] = k
                    st.append(q)
                    mem.append(q)
        mem = sorted(mem)
        ar = f4(0)
        for q in mem:
            ar = f4(ar + A[q])
        if float(g("--minarea", 0)) > 0 and ar < f4(float(g("--minarea"))):
            num[mem] = -1
            continue
        C.append(mem)
        # (a vertex given back may be taken again by a later seed)
    fm = (
        np.asarray(nb.load(d / g("--fwhm-map")).dataobj).ravel(order="F").astype(float)
        if "--fwhm-map" in o
        else None
    )
    T = np.eye(4)
    rows = []
    XF = (
        (d / "a/mri/transforms" / g("--xfm", "talairach.xfm"))
        .read_text()
        .split("Linear_Transform =")[1]
        .replace(";", "")
        .split()
    )
    XF = np.vstack([np.array(XF, float).reshape(3, 4), [0, 0, 0, 1]])
    im = nb.load(d / "a/mri/orig.mgz")
    vox = im.affine
    tk = im.header.get_vox2ras_tkr()
    T = XF @ vox @ np.linalg.inv(tk)
    for k, mem in enumerate(C):
        w1 = A[mem].astype(float)
        if "--use-avg-vertex-area" in o:
            w1[:] = f4(fa.sum() / n)
        if fm is not None:
            mm = fm[fm > 0].mean() ** 2
            q = fm[mem]
            w1 = np.where(q == 0, w1 * mm, w1 * mm / np.where(q == 0, 1, q) ** 2)
        ar = 0.0
        for q in w1:
            ar = float(f4(ar + f4(q)))
        j = mem[0]
        for q in mem:
            if abs(v[q]) > abs(v[j]):
                j = q
        z = np.append(
            xyz[mem].astype(float).mean(0) if "--centroid" in o else xyz[j].astype(float), 1
        )
        z = (T @ z)[:3]
        if "--nofixmni" not in o and "--centroid" not in o:
            M = (
                np.array([[0.99, 0, 0], [0, 0.9688, 0.0460], [0, -0.0485, 0.9189]])
                if z[2] >= 0
                else np.array([[0.99, 0, 0], [0, 0.9688, 0.0420], [0, -0.0485, 0.8390]])
            )
            z = M @ z
        rows.append(
            [k, v[j], j, ar, *z, None, None, None, len(mem), float(v[mem].astype(float).sum())]
        )
    rows.sort(key=lambda r: (-r[3], -abs(r[1])))
    if int(g("--nclusters-max", -1)) > 0:
        rows = rows[: int(g("--nclusters-max"))]
    fw = float(g("--fwhm", (d / g("--fwhmdat")).read_text() if "--fwhmdat" in o else -1))
    if csd is not None:
        N = len(csd[2])
        for r in rows:
            gt = sum(c[0] > r[3] for c in csd[2])
            ge = sum(c[0] >= r[3] for c in csd[2])
            k = max(1, (gt + ge) // 2)
            p = k / N
            cdf = stats.binom.cdf(np.arange(N + 1), N, p)
            hi1 = int(np.flatnonzero(cdf >= 0.9)[0])
            l = np.flatnonzero((cdf > 0.1)[:hi1])  # noqa: E741
            r[7:10] = p, (l[0] if len(l) else -1) / N, hi1 / N
    elif fw > 0:
        edge = np.unique(
            np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1),
            axis=0,
        )
        dist = np.linalg.norm(P[edge[:, 0]] - P[edge[:, 1]], axis=1).mean()
        ns = inside.sum() / (2 if sign == 0 else 1)
        u = stats.norm.isf(10 ** -abs(th))
        W = fw / dist / math.sqrt(4 * math.log(2))
        E = math.exp(-u * u / 2) * u * (2 * math.pi) ** -1.5 * ns / W**2
        B = E / (ns * stats.norm.sf(u))
        for r in rows:
            p = 1 - math.exp(-E * math.exp(-B * r[10]))
            r[7] = p * 2 if sign == 0 else p
            r[8] = r[9] = 0
    bf = int(g("--bonferroni", 0))
    if bf > 0 and rows and rows[0][7] is not None:
        for r in rows:
            r[7:10] = [1 - (1 - q) ** bf for q in r[7:10]]
    if rows and rows[0][7] is not None:
        rows.sort(key=lambda r: (r[7], -r[3], -abs(r[1])))
        if float(g("--cwpvalthresh", -1)) > 0:
            rows = [r for r in rows if r[7] <= float(g("--cwpvalthresh"))]
    out = []
    for i, r in enumerate(rows):
        mv = float(r[1])
        if "--sig2p-max" in o:
            mv = 10 ** -abs(mv) * (
                int(g("--bonferroni-max", 1)) if int(g("--bonferroni-max", 1)) > 1 else 1
            )
        row = (
            [i + 1, mv, r[2], r[3], *r[4:7]]
            + ([*r[7:10]] if csd is not None else [r[7]] if fw > 0 else [])
            + [r[10], r[11]]
        )
        out.append(row)
    return out


good = bad = refused = 0
for c in m.cases(int(sys.argv[2]), int(sys.argv[3])):
    if c.inputs != "small" or c.env.get("FS_CSDPVALCLUSTSIZE_GTE"):
        continue
    r = b.run_side(m.PROBE, c, None, d, root, ws)
    if "s.txt" not in r[4] or r[0] != 0:
        refused += 1
        continue
    got = [l.split() for l in r[4]["s.txt"].read_text().splitlines() if l and not l.startswith("#")]  # noqa: E741
    try:
        want = table(list(c.words))
    except Exception as e:
        print("MODEL", c.name, repr(e)[:150])
        bad += 1
        continue
    tol = lambda x: 0.006 if abs(x) < 1e4 else 0.06  # noqa: E731
    ok = len(got) == len(want) and all(
        all(
            abs(float(p) - q)
            <= (
                0.11
                if 4 <= i < 7
                else 0.02
                if i == 3 or i == len(x) - 1
                else 2e-4
                if i == 1
                else 1.1e-5
            )
            for i, (p, q) in enumerate(zip(g, x))  # noqa: B905
        )
        for g, x in zip(got, want)  # noqa: B905
    )
    good += ok
    bad += not ok
    if not ok:
        print("OTHER", c.name, len(got), len(want), " ".join(c.words)[:150])
        for g, x in list(zip(got, want))[:12]:  # noqa: B905
            if any(abs(float(p) - q) > 0.12 for p, q in zip(g, x)) or bad < 4:  # noqa: B905
                print("   ", g, [round(float(z), 4) for z in x])
                break
print("same", good, "other", bad, "no table", refused)
