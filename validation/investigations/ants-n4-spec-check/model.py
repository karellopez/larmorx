# SPDX-License-Identifier: Apache-2.0
"""The method of ``specs/N4BiasFieldCorrection.md`` (section 4) as a model in numpy, laid beside ANTs 2.6.5 on small
images and on fMRIPrep's calls. CLOSED to the implementer of the clean room (written by the spec writer, who has read
ANTs' source): ``python -P model.py small | real CASE``. The fit and the field are computed axis by axis (section 6.3)."""

import argparse
import math
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import nibabel as nb
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ants-head-compare"))
ORACLES = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles"
ANTS = str(ORACLES / "ants-2.6.5/bin/N4BiasFieldCorrection")


def basis(order: int, t: np.ndarray) -> np.ndarray:
    """The ``order + 1`` uniform B-spline weights at the fraction ``t`` of a span."""
    n = np.ones((1, t.size))
    for k in range(1, order + 1):
        new = np.zeros((k + 1, t.size))
        for j in range(k):
            new[j] += (j + 1 - t) / k * n[j]
            new[j + 1] += (t + k - 1 - j) / k * n[j]
        n = new
    return n


def axis_matrix(n: int, spans: int, order: int) -> np.ndarray:
    """Voxel (row) by control point: the weights at ``i spans / (n - 1)``."""
    p = np.arange(n) * (spans / max(n - 1, 1))
    first = np.minimum(np.floor(p).astype(int), spans - 1)
    b = basis(order, p - first)
    m = np.zeros((n, spans + order))
    for j in range(order + 1):
        m[np.arange(n), first + j] = b[j]
    return m


def along(x: np.ndarray, matrices: list[np.ndarray]) -> np.ndarray:
    for d, m in enumerate(matrices):
        x = np.moveaxis(np.tensordot(m, x, axes=(0, d)), 0, d)
    return x


def refined(c: np.ndarray, order: int) -> np.ndarray:
    """The same field on spans half as long."""
    w = np.array([math.comb(order + 1, k) for k in range(order + 2)]) / 2.0**order
    for d in range(c.ndim):
        c = np.moveaxis(c, d, 0)
        up = np.zeros((2 * c.shape[0] - 1, *c.shape[1:]))
        up[::2] = c
        full = np.zeros((up.shape[0] + order + 1, *c.shape[1:]))
        for k, v in enumerate(w):
            full[k : k + up.shape[0]] += v * up
        n = 2 * (c.shape[0] - order) + order
        c = np.moveaxis(full[order : order + n], 0, d)
    return c


def sharpen(v: np.ndarray, fwhm: float, noise: float, bins: int) -> np.ndarray:
    a, b = v.min(), v.max()
    h = (b - a) / (bins - 1)
    t = (v - a) / h
    i = np.minimum(np.floor(t).astype(int), bins - 1)
    f = np.where(i < bins - 1, t - i, 0)
    hist = np.bincount(i, 1 - f, bins) + np.bincount(np.minimum(i + 1, bins - 1), f, bins)
    size = 2 ** (math.ceil(math.log2(bins)) + 1)
    off = (size - bins) // 2
    padded = np.zeros(size)
    padded[off : off + bins] = hist
    w = fwhm / h
    k = np.minimum(np.arange(size), size - np.arange(size))
    g = 2 / w * math.sqrt(math.log(2) / math.pi) * np.exp(-4 * math.log(2) * k**2 / w**2)
    gf = np.fft.rfft(g).real
    u = np.maximum(np.fft.irfft(np.fft.rfft(padded) * gf / (gf**2 + noise), size), 0)
    c = a + (np.arange(size) - off) * h
    up, down = (np.fft.irfft(np.fft.rfft(x) * gf, size) for x in (c * u, u))
    e = np.divide(up, down, out=np.zeros(size), where=down != 0)[off : off + bins]
    return e[i] + f * (np.append(e[1:], e[-1])[i] - e[i])


def n4(image, spacing, mask=None, weight=None, *, shrink=4, levels=(50,) * 4, threshold=0.0, distance=None, mesh=None,
       order=3, fwhm=0.15, noise=0.01, bins=200, rescale=True, positive=False, trace=None, ties=None):  # fmt: skip
    dims = image.ndim
    x = image.astype(np.float64)
    use = np.ones(x.shape) if mask is None else (mask != 0).astype(float)
    use = use if weight is None else use * np.maximum(weight, 0)
    lower = [0] * dims
    spans = [1] * dims if mesh is None else list(mesh)
    if distance:
        pads = []
        for d in range(dims):
            length = np.float32(x.shape[d] - 1) * np.float32(spacing[d])
            spans[d] = math.ceil(length / np.float32(distance))
            extra = int((spans[d] * np.float32(distance) - length) / np.float32(spacing[d]) + 0.5)
            pads.append((extra // 2, extra - extra // 2))
        lower = [p[0] for p in pads]
        x, use = np.pad(x, pads), np.pad(use, pads)
    take = []
    for d in range(dims):
        n = x.shape[d]
        f = 1 if dims == 4 and d == 3 else max(shrink, 1)
        m = max(n // f, 1)
        first = math.floor((n - 1 - f * (m - 1)) / 2 + 0.5)
        first = max(first, f * math.ceil(-lower[d] / f) + lower[d])
        if ties is not None and (n - 1 - f * (m - 1)) % 2 == 1:
            first -= ties[d]
        take.append(first + f * np.arange(m))
    small, w = x[np.ix_(*take)], use[np.ix_(*take)]
    if positive:
        w = w * (small > 0)
    inside = w > 0
    log = np.where(small > 0, np.log(np.where(small > 0, small, 1)), small)
    current = log.copy()
    field = np.zeros(small.shape)
    lattice = np.zeros([s + order for s in spans])
    for level, most in enumerate(levels):
        if level:
            lattice, spans = refined(lattice, order), [2 * s for s in spans]
        b = [axis_matrix(n, s, order) for n, s in zip(small.shape, spans, strict=True)]
        omega = along(w, [m**2 for m in b])
        cubes = [m**3 / (m**2).sum(1, keepdims=True) for m in b]
        for _ in range(most):
            rest = np.zeros(small.shape)
            rest[inside] = current[inside] - sharpen(current[inside], fwhm, noise, bins)
            delta = along(w * rest, cubes)
            step = np.divide(delta, omega, out=np.zeros(delta.shape), where=omega != 0)
            lattice = lattice + step
            change = along(step, [m.T for m in b])
            field = field + change
            r = np.exp(-change[inside])
            value = r.std(ddof=1) / r.mean()
            if trace is not None:
                trace.append(value)
            current = log - field
            if value <= threshold:
                break
    b = [axis_matrix(n, s, order) for n, s in zip(x.shape, spans, strict=True)]
    whole = np.exp(along(lattice, [m.T for m in b]))
    cut = tuple(slice(o, o + n) for o, n in zip(lower, image.shape, strict=True))
    bias = whole[cut]
    corrected = image / bias
    if mask is not None:
        corrected = np.where(mask == 0, image, corrected)
        if rescale:
            got, was = corrected[mask != 0], image[mask != 0]
            slope = (was.max() - was.min()) / (got.max() - got.min())
            corrected = np.where(mask == 1, was.max() - slope * (got.max() - corrected), corrected)
    return corrected, bias


def ants(
    folder: Path, words: list[str], threads: int = 1
) -> tuple[np.ndarray, np.ndarray, list[float]]:
    env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads)}
    call = [ANTS, *words, "-o", "[c.nii,b.nii]", "-v", "1"]
    p = subprocess.run(call, cwd=folder, env=env, capture_output=True, text=True, check=False)
    if p.returncode:
        raise RuntimeError(p.stdout[-400:] + p.stderr[-400:])
    values = [float(v) for v in re.findall(r"convergence value = (\S+)", p.stdout)]
    return *(np.asarray(nb.load(folder / n).dataobj, float) for n in ("c.nii", "b.nii")), values


def beside(name: str, mine, trace, theirs) -> None:
    c, b, values = theirs
    k = min(len(trace), len(values))
    off = np.abs(np.array(trace[:k]) - values[:k]) / np.maximum(values[:k], 1e-7)
    print(
        f"{name:24} bias {np.abs(mine[1] / b - 1).max():.1e}  corrected "
        f"{np.abs(mine[0] - c).max() / np.abs(c).max():.1e}  iterations {len(trace)} {len(values)}  "
        f"their values {off[:20].max():.1e}",
        flush=True,
    )


def small() -> None:
    rng = np.random.default_rng(1)
    n, s = (30, 34, 28), (1.5, 1.25, 2.0)
    g = np.stack(np.meshgrid(*[np.linspace(-1, 1, k) for k in n], indexing="ij"))
    r = np.sqrt((g**2).sum(0))
    tissue = np.select([r < 0.35, r < 0.6, r < 0.85], [180.0, 110.0, 45.0], 8.0)
    image = tissue * np.exp(0.3 * g[0] - 0.2 * g[1] ** 2) + rng.normal(0, 2, n)
    image = np.float32(np.maximum(image, 1))
    weight = np.float32(np.exp(-4 * r**2) * (r < 0.8))
    mask = np.float32((r < 0.9) * 1.0)
    half = np.where((r > 0.8) & (r < 0.9), 0.5, mask).astype(np.float32)
    zeros = np.where(r > 0.95, 0, image).astype(np.float32)
    with tempfile.TemporaryDirectory() as t:
        folder = Path(t)
        for name, data in {"i": image, "w": weight, "m": mask, "h": half, "z": zeros}.items():
            nb.save(nb.Nifti1Image(data, np.diag([*s, 1.0])), folder / f"{name}.nii")
        i = ["-d", "3", "-i", "i.nii"]
        cases = {
            "defaults": ([], {}),
            "shrink 3, mesh": (["-s", "3", "-b", "[2x1x3]", "-c", "[20x10,0]"], {"shrink": 3, "mesh": (2, 1, 3), "levels": (20, 10)}),
            "weight": (["-w", "w.nii", "-s", "2", "-c", "[30x20,1e-5]"], {"weight": weight, "shrink": 2, "levels": (30, 20), "threshold": 1e-5}),
            "distance 40": (["-b", "[40]", "-s", "2", "-c", "[15x15,0]"], {"distance": 40, "shrink": 2, "levels": (15, 15)}),
            "distance 200": (["-b", "[200]", "-c", "[50x50,1e-7]"], {"distance": 200, "levels": (50, 50), "threshold": 1e-7}),
            "mask": (["-x", "m.nii", "-s", "1", "-c", "[10x10,0]"], {"mask": mask, "shrink": 1, "levels": (10, 10)}),
            "mask of halves": (["-x", "h.nii", "-s", "2", "-c", "[10x10,0]"], {"mask": half, "shrink": 2, "levels": (10, 10)}),
            "sharpening": (["-t", "[0.3,0.1,100]", "-s", "2", "-c", "[10x10,0]"], {"fwhm": 0.3, "noise": 0.1, "bins": 100, "shrink": 2, "levels": (10, 10)}),
            "order 2": (["-b", "[2x2x2,2]", "-s", "2", "-c", "[10x10,0]"], {"mesh": (2, 2, 2), "order": 2, "shrink": 2, "levels": (10, 10)}),
        }  # fmt: skip
        for name, (words, options) in cases.items():
            trace: list[float] = []
            mine = n4(image, s, trace=trace, **options)
            beside(name, mine, trace, ants(folder, i + words))
        trace = []
        mine = n4(zeros, s, shrink=2, levels=(10, 10), trace=trace)
        words = ["-d", "3", "-i", "z.nii", "-s", "2", "-c", "[10x10,0]"]
        beside("zeros kept", mine, trace, ants(folder, words))


def real(case: str, positive: bool) -> None:
    import compare

    words = compare.words_of(case)
    value = lambda *names: next((words[words.index(n) + 1] for n in names if n in words), None)  # noqa: E731
    image = nb.load(value("--input-image"))
    weight = value("--weight-image")
    c = value("--convergence") or "[50x50x50x50,0]"
    levels, threshold = c[1:-1].split(",")
    data = np.asarray(image.dataobj, np.float32)
    start = time.process_time()
    trace: list[float] = []
    mine = n4(
        data,
        image.header.get_zooms()[:3],
        weight=None if weight is None else np.asarray(nb.load(weight).dataobj, np.float32),
        levels=tuple(map(int, levels.split("x"))),
        threshold=float(threshold),
        distance=200 if "--bspline-fitting" in words else None,
        trace=trace,
        positive=positive,
    )
    seconds = time.process_time() - start
    for tag in ("ants-t1", "ants-t4"):
        folder = compare.WORK / case / tag
        if not (folder / "bias.nii.gz").exists():
            continue
        theirs = [
            np.asarray(nb.load(folder / f"{n}.nii.gz").dataobj, float)
            for n in ("corrected", "bias")
        ]
        values = [
            float(v)
            for v in re.findall(r"convergence value = (\S+)", (folder / "log.txt").read_text())
        ]
        beside(f"{case} {tag}", mine, trace, (*theirs, values))
        head, _ = compare.regions(case)
        d = np.log(mine[1][head] / theirs[1][head])
        print(
            f"   shape {100 * d.std():.3g} %, scale {100 * np.expm1(np.median(d)):.3g} %; {seconds:.1f} s of processor time"
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("what", choices=("small", "real"))
    p.add_argument("case", nargs="*")
    p.add_argument(
        "--positive", action="store_true", help="only voxels above 0 (larmorx's default)"
    )
    a = p.parse_args()
    if a.what == "small":
        small()
    else:
        for case in a.case:
            real(case, a.positive)
