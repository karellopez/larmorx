# SPDX-License-Identifier: Apache-2.0
"""ImageMath's fronts and filters: ``PropagateLabelsThroughMask``,
``oldPropagateLabelsThroughMask``, ``FastMarchingExtension``, ``FastMarchingSegmentation``,
``Sharpen``, ``Canny``, ``PeronaMalik``, ``Convolve``, ``InPaint`` and ``PoissonDiffusion``."""

from __future__ import annotations

import functools

import numpy as np

from larmorx_validation.parity.ants_image_math.common import (
    BOLDREF,
    FRACTIONAL,
    GM,
    HEAD,
    POSINF,
    T1_MASK,
    T1_PREP,
    F,
)
from larmorx_validation.parity.ants_image_math.labels import add as _add
from larmorx_validation.parity.ants_image_math.tables import _close, _data, put_series
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []
S3, S2, S4 = (20, 17, 13), (31, 27), (9, 8, 8, 6)
DSEG = "{in:" + F + "/anat/sub-01_dseg.nii.gz}"
DIMS = (("3", "", S3), ("2", "-2d", S2), ("4", "-4d", S4))


def add(*a, **kw):
    _add(*a, cases=CASES, **kw)


def gen(name: str) -> str:
    return "{gen:" + name + "}"


def _put(name: str, doc: str, make, affine=AFFINE):
    @builder(name)
    def build(t):
        put_series(np.asarray(make(), float), t, tr=1.5, affine=affine)

    build.__doc__ = doc


def _smooth(seed: int, shape, sigma: float = 2.0) -> np.ndarray:
    from scipy.ndimage import gaussian_filter

    d = gaussian_filter(np.random.default_rng(seed).normal(size=shape), sigma)
    return d / d.std()


def _speed(seed: int, shape) -> np.ndarray:
    """Speeds of 0.2 and more, a twentieth of the voxels 0."""
    d = np.abs(_smooth(seed, shape)) + 0.2
    d[np.random.default_rng(seed + 1).random(shape) < 0.05] = 0
    return d


def _seeds(seed: int, shape, n: int, frame: int = 1) -> np.ndarray:
    """Two cubes of 3 voxels a side for each of n labels."""
    r, d = np.random.default_rng(seed), np.zeros(shape)
    for label in range(1, n + 1):
        for _ in range(2):
            c = [r.integers(frame, k - frame - 3) for k in shape]
            d[tuple(slice(a, a + 3) for a in c)] = label
    return d


def _thin(shape) -> np.ndarray:
    d = np.zeros(shape)
    d[tuple(slice(n // 2, n // 2 + 2) for n in shape)] = 1
    return d


for _d, _n, _s in DIMS:
    _put(f"front-speed{_n}", "A smooth speed image, some voxels 0.", functools.partial(_speed, 401, _s))  # fmt: skip
    _put(f"front-seeds{_n}", "Two cubes for each of three labels (two in 4D).", functools.partial(_seeds, 403, _s, 2 if _d == "4" else 3))  # fmt: skip
    _put(f"front-values{_n}", "Values to carry outwards.", functools.partial(lambda s: _smooth(405, s) * 10 + 50, _s))  # fmt: skip
    _put(f"front-one{_n}", "The first label alone.", functools.partial(lambda s, n: _seeds(403, s, n) == 1, _s, 2 if _d == "4" else 3))  # fmt: skip
    _put(f"front-thin{_n}", "A label two voxels thick: contour everywhere.", functools.partial(_thin, _s))  # fmt: skip
_put("front-mask", "A binary mask.", lambda: _smooth(407, S3) > -0.3)
_put("front-ones", "Ones everywhere.", lambda: np.ones(S3))
_put("front-fractions", "Labels with fractions and below 0.", lambda: _seeds(403, S3, 3) * 1.5 - 1)
_put("front-none", "No label.", lambda: np.zeros(S3))


def _corner() -> np.ndarray:
    """A label in one corner of the image and another in the middle of its last face."""
    d = np.zeros(S3)
    d[0, 0, 0], d[-1, 8, 6] = 1, 2
    return d


_put("front-corner", "Seeds on the image's border.", _corner)


def _ring() -> np.ndarray:
    """A plane of mask with a hole in it: a ring."""
    d = np.zeros((17, 17))
    d[2:-2, 2:-2] = 1
    d[7:10, 7:10] = 0
    return d


def _ring_seeds() -> np.ndarray:
    d = np.zeros((17, 17))
    d[3:6, 7:10] = d[11:14, 7:10] = 1
    return d


_put("front-ring", "A square ring in 2D.", _ring)
_put("front-ring-seeds", "One label in two places of the ring.", _ring_seeds)

P = "propagate-labels"
OP, OLD = "PropagateLabelsThroughMask", "oldPropagateLabelsThroughMask"
FILES = ("o.nii.gz", "o_speed.nii.gz", "o_label.nii.gz")


def _check_nearest(args, outputs, _tmp):
    """ANTS-160: from seeds on the border each voxel gets the nearer label, by SciPy's distances
    (where they differ by more than a front's error)."""
    from scipy.ndimage import distance_transform_edt

    zooms = np.linalg.norm(AFFINE[:3, :3], axis=0)
    seeds = _data(args[4])
    far = [distance_transform_edt(seeds != k, sampling=zooms) for k in (1, 2)]
    clear = np.abs(far[0] - far[1]) > 3
    wrong = int((_data(outputs[0]) != np.where(far[0] < far[1], 1, 2))[clear].sum())
    return wrong == 0, f"{wrong} of {int(clear.sum())} voxels not of the nearer label", wrong


def _check_ring(args, outputs, _tmp):
    """ITK-161: the label's two parts merge once and close no ring."""
    from scipy.ndimage import label

    d = _data(outputs[0]) == 1
    parts, holes = label(d)[1], label(~d)[1] - 1
    return parts == 1 and holes == 0, f"{parts} part(s), {holes} closed ring(s)", holes


for dim, n, _ in DIMS:
    speed, seeds, values, thin = (gen(f"front-{k}{n}") for k in ("speed", "seeds", "values", "thin"))  # fmt: skip
    for op, word, kw in ((OP, "itk", {}), (OLD, "ants", {"out": "o.nii.gz", "outputs": FILES})):
        if op == OLD and dim == "4":
            continue
        add(f"{P}/{word}-{dim}d", P, f"grown until the time 100 (-d {dim})", op, speed, seeds, dim=dim, **kw)  # fmt: skip
        add(f"{P}/{word}-stop-{dim}d", P, "until the time 5", op, speed, seeds, "5", dim=dim, **kw)
        if dim != "4":
            for topology, name in (("1", "strict"), ("2", "no-handles")):
                add(f"{P}/{word}-{name}-{dim}d", P, f"the topology kept: {name}", op, speed, seeds, "200", topology, dim=dim, **kw)  # fmt: skip
    add(f"{P}/extension-{dim}d", P, "values carried out from a label's contour", "FastMarchingExtension", speed, thin, values, dim=dim)  # fmt: skip
add(f"{P}/topology-4d", P, "a topology check in 4D: ITK warns and makes none", OP, gen("front-speed-4d"), gen("front-seeds-4d"), "20", "1", dim="4")  # fmt: skip
add(f"{P}/mask", P, "through a binary mask", OP, gen("front-mask"), gen("front-seeds"))
add(f"{P}/mask-old", P, "with ANTs' older filter", OLD, gen("front-mask"), gen("front-seeds"), out="o.nii.gz", outputs=FILES)  # fmt: skip
add(f"{P}/border", P, "seeds on the image's border: ITK's fronts never leave it (ITK-160)", OP, gen("front-ones"), gen("front-corner"), fix_expect=_check_nearest)  # fmt: skip
add(f"{P}/ring", P, "a label in two places of a ring, without handles: ITK keeps them apart (ITK-161)", OP, gen("front-ring"), gen("front-ring-seeds"), "100", "2", dim="2", fix_expect=_check_ring)  # fmt: skip
add(f"{P}/ring-old", P, "ANTs' older filter labels what its check refuses (ANTS-215)", OLD, gen("front-ring"), gen("front-ring-seeds"), "100", "2", dim="2", out="o.nii.gz", outputs=FILES)  # fmt: skip
add(f"{P}/fractions", P, "labels with fractions and below 0", OP, gen("front-speed"), gen("front-fractions"))  # fmt: skip
add(f"{P}/no-label", P, "no label", OP, gen("front-speed"), gen("front-none"))
add(f"{P}/no-label-old", P, "no label: ANTs' older operation crashes", OLD, gen("front-speed"), gen("front-none"), out="o.nii.gz", outputs=FILES, expect="error")  # fmt: skip


def _check_inside(args, outputs, _tmp):
    """ITK-162: the labelled voxels keep their own values."""
    at = _data(args[4]) > 0
    return _close(_data(outputs[0])[at], _data(args[5])[at], "the values inside", 1e-7)


MEMORY = "ITK never writes the values of the voxels inside a label (ITK-162)"
add(f"{P}/extension-inside", P, "a label with an inside, which is memory in ANTs (ITK-162)", "FastMarchingExtension", gen("front-speed"), gen("front-one"), gen("front-values"), undefined_values=MEMORY, fix_expect=_check_inside)  # fmt: skip
add(f"{P}/extension-labels", P, "values above 1.001 beside the label", "FastMarchingExtension", gen("front-speed"), gen("front-seeds"), gen("front-values"), undefined_values=MEMORY)  # fmt: skip
add(f"{P}/extension-few", P, "two operands: nothing, exit 0", "FastMarchingExtension", gen("front-speed"), gen("front-one"), expect="error")  # fmt: skip
for _d, _n, _ in DIMS:
    add(f"{P}/disabled-{_d}d", P, "FastMarchingSegmentation: ANTs prints that it is disabled", "FastMarchingSegmentation", gen(f"front-speed{_n}"), gen(f"front-seeds{_n}"), dim=_d, expect="error")  # fmt: skip
add(f"{P}/tissues", P, "a real segmentation grown through a real brain mask", OP, T1_MASK, DSEG, "20", tier="standard")  # fmt: skip
add(f"{P}/tissues-strict", P, "the same with its topology kept", OP, T1_MASK, DSEG, "20", "1", tier="standard")  # fmt: skip


def _holes(seed: int, shape) -> np.ndarray:
    """An image with holes of 0 and a few values below 0."""
    d = _smooth(seed, shape, 1.2) * 40 + 100
    r = np.random.default_rng(seed)
    d[r.random(shape) < 0.2] = 0
    d[tuple(slice(3, 7) for _ in shape)] = 0
    d[r.random(shape) < 0.02] = -5
    return d


def _odd(seed: int, shape) -> np.ndarray:
    d = _smooth(seed, shape, 1.2) * 40 + 100
    d[tuple(k // 2 for k in shape)], d[(1,) * len(shape)] = np.nan, np.inf
    return d


def _sources(seed: int, shape) -> np.ndarray:
    r, d = np.random.default_rng(seed), np.zeros(shape)
    at = r.random(shape) < 0.03
    d[at] = r.uniform(0.1, 3, shape)[at]
    return d


for _d, _n, _s in DIMS:
    r = np.random.default_rng
    _put(f"filter-image{_n}", "A smooth image.", functools.partial(lambda s: _smooth(411, s, 1.2) * 40 + 100, _s))  # fmt: skip
    _put(f"filter-holes{_n}", "An image with holes.", functools.partial(_holes, 412, _s))
    _put(f"filter-sources{_n}", "Sources in an empty image.", functools.partial(_sources, 413, _s))
    _put(f"filter-regions{_n}", "Two regions.", functools.partial(lambda s: (_smooth(414, s) > -0.2) * 1 + (_smooth(415, s) > 1), _s))  # fmt: skip
    _put(f"filter-kernel{_n}", "A kernel of 3 voxels a side.", functools.partial(lambda k: np.random.default_rng(416).uniform(0, 1, (3,) * k), int(_d)))  # fmt: skip
    _put(f"filter-even{_n}", "A kernel of 4 x 3 x 2 x 2 voxels.", functools.partial(lambda k: np.random.default_rng(417).uniform(0, 1, (4, 3, 2, 2)[:k]), int(_d)))  # fmt: skip
_put("filter-odd", "An image with a NaN and an infinity.", functools.partial(_odd, 418, S3))
_put("filter-flat", "A constant image.", lambda: np.full(S3, 7.0))
_put("filter-thin", "An image of two slices.", lambda: _smooth(419, (12, 11, 2)) + 5)
_put("filter-fine", "Voxels of 0.05 x 0.06 x 0.1 mm.", lambda: _smooth(420, S3) * 9, affine=np.diag([-0.05, 0.06, 0.1, 1]))  # fmt: skip
_put("filter-balance", "A kernel whose sum is 0.", lambda: np.array([1.0, -1.0]).reshape(2, 1, 1))
_put("filter-wide", "A kernel wider than the image.", lambda: np.random.default_rng(421).uniform(0, 1, (25, 3, 5)))  # fmt: skip

R = "edge-filters"
SHAPES = (("odd", "a NaN and an infinity"), ("thin", "two slices"), ("fine", "tiny voxels"))
for dim, n, _ in DIMS:
    im = gen(f"filter-image{n}")
    add(f"{R}/sharpen-{dim}d", R, f"-d {dim}", "Sharpen", im, dim=dim)
    add(f"{R}/canny-{dim}d", R, "without thresholds", "Canny", im, dim=dim)
    add(f"{R}/canny-thresholds-{dim}d", R, "two thresholds, a sigma ANTs takes for a variance (ANTS-227)", "Canny", im, "2", "3", "12", dim=dim)  # fmt: skip
    add(f"{R}/diffusion-{dim}d", R, "five steps", "PeronaMalik", im, "5", "0.5", dim=dim)
add(f"{R}/sharpen-voxels", R, "differences between voxels, whatever the spacing", "Sharpen", gen("filter-image"), "0")  # fmt: skip
add(f"{R}/sharpen-flat", R, "a constant image: NaN in ITK (ITK-163)", "Sharpen", gen("filter-flat"))
add(f"{R}/canny-default-lower", R, "-1 for the default threshold; a sigma of 0", "Canny", gen("filter-image"), "0", "-1", "20")  # fmt: skip
add(f"{R}/canny-crossed", R, "a lower threshold above the upper one", "Canny", gen("filter-image"), "1", "20", "5")  # fmt: skip
add(
    f"{R}/diffusion-default",
    R,
    "one step, a conductance of 0.25",
    "PeronaMalik",
    gen("filter-image"),
)
add(f"{R}/diffusion-still", R, "a conductance of 0: nothing moves", "PeronaMalik", gen("filter-image"), "2", "0")  # fmt: skip
add(f"{R}/diffusion-fraction", R, "2.7 steps: two", "PeronaMalik", gen("filter-image"), "2.7", "2")
add(f"{R}/diffusion-flat", R, "a constant image", "PeronaMalik", gen("filter-flat"), "3")
for name, what in SHAPES:
    im = gen(f"filter-{name}")
    add(f"{R}/sharpen-{name}", R, what, "Sharpen", im)
    add(f"{R}/canny-{name}", R, what, "Canny", im, "1", "1", "2")
    add(f"{R}/diffusion-{name}", R, what, "PeronaMalik", im, "4", "1")
for name, im, tier in (("head", HEAD, "smoke"), ("infinities", POSINF, "smoke"), ("boldref", BOLDREF, "smoke"), ("t1w", T1_PREP, "standard")):  # fmt: skip
    add(f"{R}/sharpen-{name}", R, "a head", "Sharpen", im, tier=tier)
    add(f"{R}/canny-{name}", R, "a head's edges", "Canny", im, "1", "10", "40", tier=tier)
    add(f"{R}/diffusion-{name}", R, "a head", "PeronaMalik", im, "10", "0.5", tier=tier)

V = "convolution"
for dim, n, _ in DIMS:
    im, holes = gen(f"filter-image{n}"), gen(f"filter-holes{n}")
    add(f"{V}/kernel-{dim}d", V, "a kernel divided by its sum", "Convolve", im, gen(f"filter-kernel{n}"), dim=dim)  # fmt: skip
    add(f"{V}/even-{dim}d", V, "a kernel with even sides", "Convolve", im, gen(f"filter-even{n}"), dim=dim)  # fmt: skip
    add(f"{V}/inpaint-{dim}d", V, "holes filled in three steps", "InPaint", holes, "3", dim=dim)
    add(f"{V}/poisson-{dim}d", V, "Poisson's equation from a few sources", "PoissonDiffusion", gen(f"filter-sources{n}"), gen(f"filter-regions{n}"), "1", "1", "60", dim=dim)  # fmt: skip
add(f"{V}/raw", V, "a kernel as it is", "Convolve", gen("filter-image"), gen("filter-kernel"), "0")
add(f"{V}/balance", V, "a kernel whose sum is 0: ITK throws", "Convolve", gen("filter-image"), gen("filter-balance"), expect="error")  # fmt: skip
add(f"{V}/balance-raw", V, "the same as it is: differences", "Convolve", gen("filter-image"), gen("filter-balance"), "0")  # fmt: skip
add(f"{V}/wide", V, "a kernel wider than the image", "Convolve", gen("filter-image"), gen("filter-wide"))  # fmt: skip
add(f"{V}/odd", V, "a NaN and an infinity", "Convolve", gen("filter-odd"), gen("filter-kernel"))
add(f"{V}/no-kernel", V, "no kernel: ANTs aborts", "Convolve", gen("filter-image"), expect="error")
add(f"{V}/inpaint-default", V, "one step", "InPaint", gen("filter-holes"))
add(f"{V}/inpaint-reach", V, "a reach of 2.1 mm: the farther neighbours hardly count", "InPaint", gen("filter-holes"), "4", "2.1")  # fmt: skip
add(f"{V}/inpaint-none", V, "no step", "InPaint", gen("filter-holes"), "0")
add(f"{V}/inpaint-odd", V, "a NaN is a hole, too", "InPaint", gen("filter-odd"), "2")
add(f"{V}/inpaint-boldref", V, "a real BOLD reference outside its head", "InPaint", BOLDREF, "5")
SRC, REG = gen("filter-sources"), gen("filter-regions")
add(f"{V}/poisson-default", V, "a sigma of 1 mm, the region 1, 500 steps", "PoissonDiffusion", SRC, REG)  # fmt: skip
add(f"{V}/poisson-threshold", V, "until the mean changes by 0.001", "PoissonDiffusion", SRC, REG, "1.5", "2", "50", "0.001")  # fmt: skip
add(f"{V}/poisson-no-region", V, "a region nobody drew: zeros", "PoissonDiffusion", SRC, REG, "1", "5")  # fmt: skip
add(f"{V}/poisson-no-step", V, "no step", "PoissonDiffusion", SRC, REG, "1", "1", "0")
add(f"{V}/poisson-falling", V, "a mean that falls: ANTs stops at once (ANTS-228)", "PoissonDiffusion", FRACTIONAL, gen("poisson-region"), "2", "1", "20")  # fmt: skip
add(f"{V}/poisson-few", V, "no label image: ANTs aborts", "PoissonDiffusion", SRC, expect="error")
add(f"{V}/inpaint-gm", V, "a real tissue map", "InPaint", GM, "3", tier="standard")


@builder("poisson-region")
def _(t):
    """The voxels of the fractional image that are above 0 and below its sources' values."""
    from larmorx_validation.parity.ants_inputs import path

    d = _data(str(path("fractional-float32")))
    put_series(((d > 0) & (d < 0.2)).astype(float), t)
