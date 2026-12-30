# SPDX-License-Identifier: Apache-2.0
"""``specs/antsRegistration.md``'s mathematics, written from its text in numpy and laid beside ANTs on small images
(double precision, one thread, no voxels drawn). CLOSED to the clean room of antsRegistration.

    WORK=<a scratch folder> python -P model.py [case ...]
"""

import os
import re
import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates
from scipy.special import ive

WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", Path(__file__).resolve().parents[7]))
ORACLES = WORKSPACE / "oracles"
FIXED = (
    ORACLES
    / "templateflow/tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-02_desc-fMRIPrep_boldref.nii.gz"
)
MOVING = (
    ORACLES
    / "fmriprep-25.2.6/ds005454-sub-16-noreconall/out/sub-16/func/sub-16_task-rest_desc-hmc_boldref.nii.gz"
)
EPS = np.finfo(float).eps


class Grid:
    """Section 3's geometry: index to millimetres (LPS)."""

    def __init__(self, size, origin, spacing, direction):
        self.size, self.origin = tuple(int(n) for n in size), np.asarray(origin, float)
        self.spacing, self.direction = np.asarray(spacing, float), np.asarray(direction, float)
        self.matrix = self.direction @ np.diag(self.spacing)

    def points(self):
        i = np.stack(np.meshgrid(*(np.arange(n) for n in self.size), indexing="ij"), -1)
        return i @ self.matrix.T + self.origin

    def index(self, x):
        return (x - self.origin) @ np.linalg.inv(self.matrix).T

    def shrunk(self, f):
        """Section 4.3."""
        s = self.spacing
        first = int(np.argmin(s))
        k = [0, 0, 0]
        for d in range(3):
            off = [abs(j * s[d] - f * s[first]) for j in range(1, f + 1)]
            k[d] = f if d == first else 1 + int(np.argmin(off))
        size = [max(1, n // j) for n, j in zip(self.size, k, strict=True)]
        spacing = s * k
        middle = self.origin + self.matrix @ ((np.array(self.size) - 1) / 2)
        origin = middle - self.direction @ (spacing * (np.array(size) - 1) / 2)
        return Grid(size, origin, spacing, self.direction)


def load(path):
    image = nb.load(path)
    a = np.diag([-1.0, -1, 1, 1]) @ image.affine
    s = np.sqrt((a[:3, :3] ** 2).sum(0))
    return np.asarray(image.dataobj, float), Grid(image.shape[:3], a[:3, 3], s, a[:3, :3] / s)


def read(data, grid, x, outside=0.0):
    """Section 4.1: trilinear at points; and which points are inside."""
    c = grid.index(x)
    n = np.array(grid.size)
    inside = ((c >= -0.5) & (c < n - 0.5)).all(-1)
    v = map_coordinates(data, np.moveaxis(c, -1, 0), order=1, mode="nearest")
    return np.where(inside, v, outside), inside


def read_vectors(u, grid, x):
    return np.stack([read(u[..., k], grid, x)[0] for k in range(3)], -1)


def smoothed(v, sigma):
    """Section 4.3, in voxels: the recursive filter ANTs uses (SimpleITK's), or a true Gaussian (``GAUSSIAN=1``)."""
    if not sigma:
        return v
    if os.environ.get("GAUSSIAN"):
        return gaussian_filter(v, sigma, mode="nearest")
    import SimpleITK as sitk

    return sitk.GetArrayFromImage(
        sitk.SmoothingRecursiveGaussian(sitk.GetImageFromArray(v), sigma)
    ).astype(float)


# ---- 4.2


def quantile(counts, low, high, p):
    """Of a histogram whose bins have the edges ``low``, ``high``, linear inside a bin."""
    part = np.cumsum(counts) / counts.sum()
    k = int(np.searchsorted(part, p))
    before = part[k - 1] if k else 0.0
    return low[k] + (p - before) / (part[k] - before) * (high[k] - low[k])


def winsorized(v, lo, hi):
    a, b = v.min(), v.max()
    b += (b - a) / 256 / 10
    counts, edges = np.histogram(v, 256, (a, b))
    q = [quantile(counts, edges[:-1], edges[1:], p) for p in (lo, hi)]
    return np.clip((v - q[0]) / (q[1] - q[0]), 0, 1)


def matched(m, f):
    def marks(v):
        mean = v.mean()
        counts, edges = np.histogram(v[v >= mean], 256, (mean, v.max()))
        q = [quantile(counts, edges[:-1], edges[1:], j / 13) for j in range(1, 13)]
        return np.array([v.min(), mean, *q, v.max()])

    return np.interp(m, marks(m), marks(f))


# ---- 4.6 and 4.7


def gaussian(u, variance):
    """Step 4: the discrete Gaussian, the faces 0."""
    if variance <= 0:
        return u
    w = [ive(0, variance)]
    while w[0] + 2 * sum(w[1:]) < 1 - 0.001:
        w.append(ive(len(w), variance))
    w = np.array(w[:0:-1] + w)
    w /= w.sum()
    out = u
    r = len(w) // 2
    for axis in range(3):
        n = u.shape[axis]
        out = sum(
            c * np.take(out, np.clip(np.arange(n) + k - r, 0, n - 1), axis) for k, c in enumerate(w)
        )
    part = min(1.0, variance / 0.5) if variance < 0.5 else 1.0
    if variance < 0.5:
        part = 1 - variance / 0.5
    out = part * out + (1 - part) * u
    return faces(out)


def faces(u):
    u = u.copy()
    for axis in range(3):
        for end in (0, -1):
            at = [slice(None)] * 4
            at[axis] = end
            u[tuple(at)] = 0
    return u


def scaled(u, step, grid):
    longest = np.sqrt(((u / grid.spacing) ** 2).sum(-1)).max()
    return u * (step / longest if longest > 0 else step)


def compose(u, w, grid):
    """(id + u) after (id + w)."""
    return w + read_vectors(u, grid, grid.points() + w)


def inverse(w, start, grid):
    v = start.copy()
    x = grid.points()
    for k in range(20):
        e = v + read_vectors(w, grid, x + v)
        size = np.sqrt(((e / grid.spacing) ** 2).sum(-1))
        tau = 0.75 if k == 0 else 0.5
        cut = np.where(size > tau * size.max(), tau * size.max() / np.maximum(size, 1e-300), 1.0)
        v = faces(v - tau * e * cut[..., None])
        # the first error of an iteration's inverse is the update itself, 0.1 voxel at its longest when the gradient
        # step is 0.1: a tie that the last digit decides (TIE: the limit moved by that much)
        if size.max() <= 0.1 * (1 + float(os.environ.get("TIE", 0))) or size.mean() <= 0.001:
            break
    return v


def slope(m, grid):
    """Central differences in millimetres along the world axes (these grids' axes are the world's)."""
    g = np.stack(np.gradient(m), -1)
    for axis in range(
        3
    ):  # half a voxel beyond the first voxel is still inside, beyond the last is not
        first, last = [slice(None)] * 3, [slice(None)] * 3
        first[axis], last[axis] = 0, -1
        g[(*first, axis)] /= 2
        g[(*last, axis)] = 0
    return (g / grid.spacing) @ grid.direction.T


def box(v, r):
    """The window's sums, each added up on its own (``RUNNING=1``: from running sums, whose rounding shows)."""
    if not os.environ.get("RUNNING"):
        for axis in range(3):
            n = v.shape[axis]
            wide = np.zeros([k + 2 * r * (d == axis) for d, k in enumerate(v.shape)])
            wide[tuple(slice(r, r + n) if d == axis else slice(None) for d in range(3))] = v
            v = sum(np.take(wide, np.arange(n) + k, axis) for k in range(2 * r + 1))
        return v
    for axis in range(3):
        n = v.shape[axis]
        c = np.concatenate([np.zeros_like(np.take(v, [0], axis)), np.cumsum(v, axis)], axis)
        i = np.arange(n)
        v = np.take(c, np.minimum(i + r + 1, n), axis) - np.take(c, np.maximum(i - r, 0), axis)
    return v


def cc(f, m, masks, grid, r):
    valid = masks[0] & masks[1]
    n = box(valid.astype(float), r)
    f0, m0 = f * valid, m * valid
    with np.errstate(divide="ignore", invalid="ignore"):
        sf, sm = box(f0, r), box(m0, r)
        a = box(f0 * m0, r) - sf * sm / n
        b = box(f0 * f0, r) - sf * sf / n
        c = box(m0 * m0, r) - sm * sm / n
        value = np.where(np.abs(b * c) > EPS, a * a / (b * c), 1.0)
        factor = 2 * a / (b * c) * ((f - sf / n) - a / c * (m - sm / n))
    use = valid & (b > EPS) & (c > EPS)
    factor = np.where(use, factor, 0)
    return -value[valid].mean(), factor[..., None] * slope(m, grid)


def b3(u):
    a = np.abs(u)
    return np.where(a < 1, (4 - 6 * a**2 + 3 * a**3) / 6, np.where(a < 2, (2 - a) ** 3 / 6, 0))


def b3_slope(u):
    a, s = np.abs(u), np.sign(u)
    return s * np.where(a < 1, -2 * a + 1.5 * a**2, np.where(a < 2, -0.5 * (2 - a) ** 2, 0))


def table(f, m, ranges, n):
    (fa, fb), (ma, mb) = ranges
    df, dm = (fb - fa) / (n - 4), (mb - ma) / (n - 4)
    tf, tm = f / df - fa / df + 2, m / dm - ma / dm + 2
    i = np.clip(tf.astype(int), 2, n - 3)
    j = np.clip(tm.astype(int), 2, n - 3)[:, None] + np.arange(-1, 3)
    p = np.zeros((n, n))
    np.add.at(p, (np.broadcast_to(i[:, None], j.shape), j), b3(j - tm[:, None]))
    p /= p.sum()
    pf, pm = p.sum(1), p.sum(0)
    use = (p > EPS) & (pf[:, None] > EPS) & (pm > EPS)
    with np.errstate(divide="ignore", invalid="ignore"):
        ratio = np.where(use, np.log(p / pm), 0)
        value = -np.where(use, p * (ratio - np.log(pf)[:, None]), 0).sum()
    pull = (b3_slope(tm[:, None] - j) * ratio[i[:, None], j]).sum(1) / (len(f) * dm)
    return value, pull


def mattes(f, m, masks, grid, n):
    """Each image's range inside its own mask."""
    valid = masks[0] & masks[1]
    ranges = [(v[k].min(), v[k].max()) for v, k in ((f, masks[0]), (m, masks[1]))]
    value, pull = table(f[valid], m[valid], ranges, n)
    u = np.zeros((*f.shape, 3))
    u[valid] = pull[:, None] * slope(m, grid)[valid]
    return value, u


def mean_squares(f, m, masks, grid, _):
    """Section 8.2."""
    valid = masks[0] & masks[1]
    return ((f - m)[valid] ** 2).mean(), (np.where(valid, 2 * (f - m), 0))[..., None] * slope(
        m, grid
    )


def demons(f, m, masks, grid, _):
    valid = masks[0] & masks[1]
    g, off = slope(f, grid), f - m
    under = (g**2).sum(-1) + off**2 / (grid.spacing**2).mean()
    use = valid & (np.abs(off) >= 0.001) & (under >= 1e-9)
    return (off[valid] ** 2).mean(), np.where(use, off / np.where(use, under, 1), 0)[..., None] * g


def joint_histogram(f, m, masks, grid, n, swapped=True):
    """Section 8.2's MI2; ``swapped``: with ANTs' margins in each other's place (ITK-18)."""
    valid = masks[0] & masks[1]
    h = 1 / (n - 5)
    a, b = (
        (v[valid] - v[k].min()) / (v[k].max() - v[k].min())
        for v, k in ((f, masks[0]), (m, masks[1]))
    )
    p = np.zeros((n, n))
    np.add.at(p, tuple(np.floor(v / h + 2 + 0.5).astype(int) for v in (a, b)), 1)
    p /= valid.sum()
    w = [ive(0, 1.0)]
    while w[0] + 2 * sum(w[1:]) < 1 - 0.01:
        w.append(ive(len(w), 1.0))
    w = np.array(w[:0:-1] + w) / (w[0] + 2 * sum(w[1:]))
    reach = len(w) // 2
    for axis in range(2):
        at = [np.clip(np.arange(n) + k - reach, 0, n - 1) for k in range(len(w))]
        p = sum(c * np.take(p, i, axis) for c, i in zip(w, at, strict=True))
    pf, pm = p.sum(1), p.sum(0)
    if swapped:
        pf, pm = pm, pf
    under = pf[:, None] * pm
    use = (under > EPS) & (p / np.where(under > EPS, under, 1) > EPS)
    value = -(p[use] * np.log(p[use] / under[use])).sum() / np.log(2)
    place = lambda v: v / h + 2  # noqa: E731
    table_at = lambda u, v: map_coordinates(p, [place(u), place(v)], order=1, mode="nearest")  # noqa: E731
    margin_at = lambda v: map_coordinates(pm, [place(v)], order=1, mode="nearest")  # noqa: E731
    low, high = np.clip(b - h / 2, h, 1), np.clip(b + h / 2, h, 1)
    wide = np.where(high > low, high - low, np.inf)
    here, there = table_at(a, b), margin_at(b)
    d_here = (table_at(a, high) - table_at(a, low)) / wide
    d_there = (margin_at(high) - margin_at(low)) / wide
    fine = (here > 1e-16) & (there > 1e-16)
    here, there = np.where(fine, here, 1), np.where(fine, there, 1)
    pull = np.where(fine, np.log(2) * d_there * here / there - d_here * np.log(here / there), 0)
    u = np.zeros((*f.shape, 3))
    u[valid] = pull[:, None] * slope(m, grid)[valid]
    return value, u


METRICS = {
    "MI2": joint_histogram,
    "CC": cc,
    "Mattes": mattes,
    "MeanSquares": mean_squares,
    "Demons": demons,
}


def convergence(values, window):
    """Section 4.8."""
    if len(values) < window:
        return np.finfo(float).max
    z = np.array(values[-window:]) / np.abs(values).sum()
    b = np.minimum(np.arange(window) / (window - 1), 0.9999)
    a = 1 - b
    q = a * a + b * b
    return (a**3 * z / q).sum() / (a**2).sum() - (b**3 * z / q).sum() / (b**2).sum()


def syn(
    pairs, levels, step, vu, vt, affine, grid, weights=None, masks=(None, None), stop=(1e-6, 10)
):
    """Section 4.6. ``pairs``: (kind, parameter, weight, fixed, moving, moving's grid)."""
    maps, before, lines = None, None, []
    a, c, t = affine
    lin = lambda x: (x - c) @ a.T + c + t  # noqa: E731
    for iterations, factor, sigma in levels:
        g = grid.shrunk(factor)
        x = g.points()
        if maps is None:
            maps = [np.zeros((*g.size, 3)) for _ in range(4)]
        elif before.size != g.size:
            maps = [read_vectors(u, before, x) for u in maps]
        before = g
        pf, pfi, pm, pmi = maps
        smooth = [
            (k, p, w, *(smoothed(v, sigma) for v in (f, m)), mg) for k, p, w, f, m, mg in pairs
        ]
        values = []
        for _ in range(iterations):
            xf, xm = x + pfi, lin(x + pmi)
            valid = []
            for mask, mg, y in ((masks[0], grid, xf), (masks[1], pairs[0][5], xm)):
                valid.append(np.ones(g.size, bool))
                if mask is not None:
                    i = np.floor(mg.index(y) + 0.5).astype(int)
                    ok = ((i >= 0) & (i < np.array(mg.size))).all(-1)
                    i = np.where(ok[..., None], i, 0)
                    valid[-1] &= ok & (mask[i[..., 0], i[..., 1], i[..., 2]] != 0)
            found = [[], []]
            for kind, p, w, f, m, mg in smooth:
                fm, mm = read(f, grid, xf)[0], read(m, mg, xm)[0]
                how = METRICS[kind]
                found[0].append((w, *how(fm, mm, valid, g, p)))
                found[1].append((w, *how(mm, fm, valid[::-1], g, p)))
            updates = []
            for rows in found:
                if len(rows) == 1:
                    u = rows[0][2]
                else:
                    sizes = [np.sqrt((r[2] ** 2).sum()) for r in rows]
                    total = sum(r[0] for r in rows)
                    u = np.mean(sizes) * sum(
                        r[0] / total / s * r[2] for r, s in zip(rows, sizes, strict=True)
                    )
                if weights is not None:
                    u = u * weights
                updates.append(scaled(gaussian(u, vu), step, g))
            values.append((found[0][0][1] + found[1][0][1]) / 2)
            pf, pm = (
                gaussian(compose(u, w, g), vt) for u, w in zip(updates, (pf, pm), strict=True)
            )
            pfi = inverse(pf, pfi, g)
            pf = inverse(pfi, pf, g)
            pmi = inverse(pm, pmi, g)
            pm = inverse(pmi, pm, g)
            lines.append((values[-1], convergence(values, stop[1])))
            if lines[-1][1] < stop[0]:
                break
        maps = [pf, pfi, pm, pmi]
    pf, pfi, pm, pmi = maps
    return compose(pmi, pf, before), compose(pfi, pm, before), before, lines


# ---- beside ANTs


def ants(work, words):
    env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1", "ANTS_RANDOM_SEED": "1"}
    words = ["-d", "3", "-o", str(work / "o_"), "-v", *words]
    program = str(ORACLES / "ants-2.6.5/bin/antsRegistration")
    p = subprocess.run([program, *words], env=env, capture_output=True, text=True, check=True)
    found = re.findall(r"DIAGNOSTIC, *\d+, *(\S+), *(\S+),", p.stdout)
    return [(float(a), float(b)) for a, b in found]


def field(path):
    image = nb.load(path)
    return np.asarray(image.dataobj, float).reshape(*image.shape[:3], 3)


def main():
    work = Path(os.environ["WORK"])
    work.mkdir(parents=True, exist_ok=True)
    f, fg = load(FIXED)
    m, mg = load(MOVING)
    # a start that lays them roughly on each other: a plain affine of our own, written as ITK's text file
    start = (np.diag([0.95, 1.02, 0.97]), np.zeros(3), np.array([1.5, -8.0, 6.0]))
    text = "#Insight Transform File V1.0\n#Transform 0\nTransform: AffineTransform_double_3_3\nParameters: "
    text += (
        " ".join(repr(float(v)) for v in (*start[0].ravel(), *start[2]))
        + "\nFixedParameters: 0 0 0\n"
    )
    (work / "start.txt").write_text(text)
    rng = np.random.default_rng(3)
    ball = lambda g, r: np.linalg.norm(g.points() - g.points().reshape(-1, 3).mean(0), axis=-1) < r  # noqa: E731
    fmask, mmask = ball(fg, 75.0), ball(mg, 80.0)
    for name, mask, like in (("fmask", fmask, FIXED), ("mmask", mmask, MOVING)):
        nb.save(
            nb.Nifti1Image(mask.astype(np.uint8), nb.load(like).affine), work / f"{name}.nii.gz"
        )
    for name, v, like in (("f2", f, FIXED), ("m2", m, MOVING)):
        twin = gaussian_filter(v, 1.0) - gaussian_filter(v, 2.0) + rng.normal(0, 1e-3, v.shape)
        nb.save(
            nb.Nifti1Image(twin.astype(np.float32), nb.load(like).affine), work / f"{name}.nii.gz"
        )
    f2, m2 = load(work / "f2.nii.gz")[0], load(work / "m2.nii.gz")[0]
    ready = lambda a, b, lo=0.0, hi=1.0: (  # noqa: E731
        winsorized(a, lo, hi),
        matched(winsorized(b, lo, hi), winsorized(a, lo, hi)),
    )
    plain = (winsorized(f, 0, 1), winsorized(m, 0, 1))
    r = ["-r", str(work / "start.txt")]
    cases = {
        "cc": (["-t", "SyN[0.1,3,0]", "-m", f"CC[{FIXED},{MOVING},1,2]", "-c", "[4,1e-6,3]", "-f", "3", "-s", "0vox"],
            dict(pairs=[("CC", 2, 1, *plain, mg)], levels=[(4, 3, 0)], step=0.1, vu=3, vt=0, stop=(1e-6, 3))),
        "cc-levels-matching": (["-t", "SyN[0.2,3,0.3]", "-m", f"CC[{FIXED},{MOVING},1,4]", "-c", "[3x2,1e-6,2]", "-f", "4x3",
            "-s", "0x0vox", "-u", "1", "-w", "[0.01,0.99]"],
            dict(pairs=[("CC", 4, 1, *ready(f, m, 0.01, 0.99), mg)], levels=[(3, 4, 0), (2, 3, 0)], step=0.2, vu=3, vt=0.3,
            stop=(1e-6, 2))),
        "cc-smoothed": (["-t", "SyN[0.1,3,0]", "-m", f"CC[{FIXED},{MOVING},1,2]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "1.5vox"],
            dict(pairs=[("CC", 2, 1, *plain, mg)], levels=[(3, 3, 1.5)], step=0.1, vu=3, vt=0, stop=(1e-6, 3))),
        "mattes-weights": (["-t", "SyN[0.8,6,10]", "-m", f"Mattes[{FIXED},{MOVING},1,48]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "0vox",
            "-g", "0.1x1x0.1"],
            dict(pairs=[("Mattes", 48, 1, *plain, mg)], levels=[(3, 3, 0)], step=0.8, vu=6, vt=10, weights=np.array([0.1, 1, 0.1]),
            stop=(1e-6, 3))),
        "two-metrics-masks": (["-t", "SyN[0.1,3,0]", "-m", f"CC[{FIXED},{MOVING},0.7,2]", "-m",
            f"Mattes[{work}/f2.nii.gz,{work}/m2.nii.gz,0.3,32]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "0vox",
            "-x", f"[{work}/fmask.nii.gz,{work}/mmask.nii.gz]"],
            dict(pairs=[("CC", 2, 0.7, *plain, mg), ("Mattes", 32, 0.3, winsorized(f2, 0, 1), winsorized(m2, 0, 1), mg)],
            levels=[(3, 3, 0)], step=0.1, vu=3, vt=0, masks=(fmask, mmask), stop=(1e-6, 3))),
        "mean-squares": (["-t", "SyN[0.1,3,0]", "-m", f"MeanSquares[{FIXED},{MOVING},1]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "0vox"],
            dict(pairs=[("MeanSquares", 0, 1, *plain, mg)], levels=[(3, 3, 0)], step=0.1, vu=3, vt=0, stop=(1e-6, 3))),
        "joint-histogram": (["-t", "SyN[0.1,3,0]", "-m", f"MI2[{FIXED},{MOVING},1,32]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "0vox"],
            dict(pairs=[("MI2", 32, 1, *plain, mg)], levels=[(3, 3, 0)], step=0.1, vu=3, vt=0, stop=(1e-6, 3))),
        "demons": (["-t", "SyN[0.1,3,0]", "-m", f"Demons[{FIXED},{MOVING},1]", "-c", "[3,1e-6,3]", "-f", "3", "-s", "0vox"],
            dict(pairs=[("Demons", 0, 1, *plain, mg)], levels=[(3, 3, 0)], step=0.1, vu=3, vt=0, stop=(1e-6, 3))),
    }  # fmt: skip
    for name in sys.argv[1:] or [*cases, "linear"]:
        if name == "linear":
            linear(work, plain, fg, mg, start, r)
            continue
        words, given = cases[name]
        lines = ants(work, [*r, *words])
        theirs = [field(work / f"o_1{k}Warp.nii.gz") for k in ("", "Inverse")]
        forward, back, _, mine = syn(affine=start, grid=fg, **given)
        print(f"{name}: iterations ANTs {len(lines)}, the text {len(mine)}")
        for a, b in zip(lines, mine, strict=False):
            print(f"   value {a[0]:.9f} {b[0]:.9f}   convergence {a[1]:.6g} {b[1]:.6g}")
        for what, x, y in (("forward", theirs[0], forward), ("inverse", theirs[1], back)):
            d = np.linalg.norm(x - y, axis=-1)
            size = np.linalg.norm(x, axis=-1)
            print(
                f"   {what}: longest {size.max():.4f} mm, apart mean {d.mean():.2e}, most {d.max():.2e} mm"
            )


def linear(work, plain, fg, mg, start, r):
    """Section 4.5's value at the start, on every voxel of a level's grid, and its stop rule's number."""
    words = [
        "-t",
        "Affine[0.1]",
        "-m",
        f"Mattes[{FIXED},{MOVING},1,32]",
        "-c",
        "[30,1e-7,5]",
        "-f",
        "2",
        "-s",
        "0vox",
    ]
    lines = ants(work, [*r, *words])
    a, c, t = start
    x = fg.shrunk(2).points()
    f, _ = read(plain[0], fg, x)
    m, ok = read(plain[1], mg, (x - c) @ a.T + c + t)
    ranges = [(v.min(), v.max()) for v in plain]
    value, _ = table(f[ok], m[ok], ranges, 32)
    print(f"linear: Mattes' value at the start {lines[0][0]:.12f} {value:.12f}")
    a, b = f[ok] - f[ok].mean(), m[ok] - m[ok].mean()
    for name, own in (
        ("GC", -((a @ b) ** 2) / (a @ a) / (b @ b)),
        ("MeanSquares", ((f - m)[ok] ** 2).mean()),
    ):
        their = ants(work, [*r, *[w.replace("Mattes", name).replace("[30,", "[1,") for w in words]])
        print(f"   {name}'s value at the start {their[0][0]:.12f} {own:.12f}")
    seen = [v for v, _ in lines]
    apart = [abs(convergence(seen[:k], 5) - lines[k - 1][1]) for k in range(5, len(seen) + 1)]
    print(
        f"   {len(seen)} iterations; the stop rule's number apart by at most {max(apart):.1e} (its size {lines[4][1]:.1e})"
    )


if __name__ == "__main__":
    main()
