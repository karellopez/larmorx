# SPDX-License-Identifier: Apache-2.0
"""ImageMath's metrics between images, tables of images, blobs, landmark files and headers:
``NeighborhoodCorrelation``, ``NormalizedCorrelation``, ``Mattes``, ``Demons``,
``ConvertImageSetToMatrix``, ``RandomlySampleImageSetToCSV``, ``ConvertImageSetToEigenvectors``,
``TimeSeriesRegionCorr``, ``BlobDetector``, ``MatchBlobs``, ``ConvertLandmarkFile``,
``CompareHeadersAndImages`` and ``PH``.

``RandomlySampleImageSetToCSV`` and ``MatchBlobs`` draw voxels with a generator ANTs seeds from the
clock: ``validation/investigations/ants-clock-seed/`` compares them exactly, with the clock held."""

from __future__ import annotations

import functools

import numpy as np

from larmorx_validation.parity.ants_image_math.common import (
    BOLD_MASK,
    BOLDREF,
    MNI_2MM,
    MNI_2MM_MASK,
    T1_PREP,
    T1_RAW,
)
from larmorx_validation.parity.ants_image_math.labels import add as _add
from larmorx_validation.parity.ants_image_math.tables import _data, put_series
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []
S3, S2, S4 = (18, 15, 12), (31, 27), (9, 8, 8, 6)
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


def _image(seed: int, shape, sigma: float = 1.2) -> np.ndarray:
    from scipy.ndimage import gaussian_filter

    d = gaussian_filter(np.random.default_rng(seed).normal(size=shape), sigma)
    return d / d.std() * 40 + 100


def _moved(seed: int, shape) -> np.ndarray:
    """The image of this seed moved by 0.8 voxels, brighter, with noise."""
    from scipy.ndimage import shift

    d = shift(_image(seed, shape), 0.8, mode="nearest") * 1.3
    return d + np.random.default_rng(seed + 1).normal(0, 4, shape)


for _d, _n, _s in DIMS:
    _put(f"metric-fixed{_n}", "A smooth image.", functools.partial(_image, 501, _s))
    _put(f"metric-moving{_n}", "The same moved, brighter, with noise.", functools.partial(_moved, 501, _s))  # fmt: skip
    _put(f"metric-mask{_n}", "Half of the grid.", functools.partial(lambda s: _image(503, s, 2) > 100, _s))  # fmt: skip
    _put(f"metric-labels{_n}", "Labels 1 and 3.", functools.partial(lambda s: (_image(503, s, 2) > 112) * 1 + (_image(504, s, 2) > 120) * 2, _s))  # fmt: skip
OTHER = AFFINE.copy()
OTHER[:3, 3] += [4, -3, 2]
_put("metric-other", "An image on another grid.", lambda: _image(505, (14, 13, 11)), affine=OTHER)
_put("metric-flat", "A constant image.", lambda: np.full(S3, 3.0))
_put("metric-thin", "Three slices.", lambda: _image(507, (13, 12, 3)))
_put("metric-nothing", "Zeros.", lambda: np.zeros(S3))


def _odd() -> np.ndarray:
    d = _image(506, S3)
    d[9, 7, 6], d[1, 1, 1] = np.nan, np.inf
    return d


_put("metric-odd", "An image with a NaN and an infinity.", _odd)

M = "image-metrics"
CC, NC, MI = "NeighborhoodCorrelation", "NormalizedCorrelation", "Mattes"


def metric(cid: str, what: str, op: str, *operands, **kw):
    add(f"{M}/{cid}", M, what, op, *operands, stdout=True, outputs=(), **kw)


for dim, n, _ in DIMS:
    a, b, m = (gen(f"metric-{k}{n}") for k in ("fixed", "moving", "mask"))
    metric(f"cc-{dim}d", "local correlations in windows of radius 5", CC, a, b, dim=dim)
    metric(f"cc-2-{dim}d", "windows of radius 2, within a mask", CC, a, b, "2", m, dim=dim)
    metric(f"nc-{dim}d", "the correlation of two images", NC, a, b, dim=dim)
    metric(f"nc-mask-{dim}d", "within a mask", NC, a, b, m, dim=dim)
    metric(f"mattes-{dim}d", "the mutual information with 32 bins", MI, a, b, dim=dim)
    metric(f"mattes-mask-{dim}d", "with 20 bins, within a mask", MI, a, b, "20", m, dim=dim)
    metric(f"demons-{dim}d", "Demons prints nothing in ANTs (ANTS-229)", "Demons", a, b, dim=dim)
A, B, G = gen("metric-fixed"), gen("metric-moving"), gen("metric-other")
for op, word in ((CC, "cc"), (NC, "nc"), (MI, "mattes")):
    metric(f"{word}-same", "an image and itself", op, A, A)
    metric(f"{word}-grids", "a moving image on another grid", op, A, G)
    metric(f"{word}-odd", "a NaN and an infinity", op, gen("metric-odd"), A)
    metric(f"{word}-real", "a real T1w and the template", op, T1_RAW, MNI_2MM, tier="standard")
THIN = gen("metric-thin")
for op, word in ((CC, "cc"), (NC, "nc"), (MI, "mattes")):
    metric(
        f"{word}-thin",
        "a second image of three slices: ANTs aborts (ANTS-235)",
        op,
        A,
        THIN,
        expect="error",
    )
    metric(f"{word}-thin-first", "a first image of three slices", op, THIN, A)
metric("cc-0", "windows of one voxel: rounding errors in ANTs (ANTS-232)", CC, A, B, "0")
metric("cc-flat", "a constant image", CC, A, gen("metric-flat"))
metric("nc-flat", "a constant image", NC, A, gen("metric-flat"))
metric("mattes-flat", "a constant image: ITK throws", MI, A, gen("metric-flat"), expect="error")
# With 5 bins the information is 0, and its rounding errors follow the threads.
metric("mattes-4", "4 bins: ITK takes 5", MI, A, B, "4", ants_threads=1)
metric("nc-no-overlap", "a mask of zeros", NC, A, B, gen("metric-nothing"))
metric("missing", "a second image that is not there: ITK throws", NC, A, "{missing:none.nii}", expect="error")  # fmt: skip

T = "image-tables"
for dim, n, _ in DIMS:
    a, b, m = (gen(f"metric-{k}{n}") for k in ("fixed", "moving", "mask"))
    for option, how in (("0", "a column"), ("1", "a row")):
        add(f"{T}/matrix-{option}-{dim}d", T, f"{how} per image, as an image", "ConvertImageSetToMatrix", option, m, a, b, dim=dim)  # fmt: skip
        add(f"{T}/csv-{option}-{dim}d", T, f"{how} per image, as a table", "ConvertImageSetToMatrix", option, m, a, b, dim=dim, out="o.csv")  # fmt: skip
    add(f"{T}/samples-{dim}d", T, "five random samples of each image (ANTs' seed is the clock's)", "RandomlySampleImageSetToCSV", "5", a, b, dim=dim, out="o.csv", outputs=(), nondeterministic="a seed from the clock")  # fmt: skip
MASK = gen("metric-mask")
add(f"{T}/dots", T, "a table's name with another dot: ANTs aborts (ANTS-170)", "ConvertImageSetToMatrix", "1", MASK, A, out="o.a.csv", expect="error")  # fmt: skip
add(f"{T}/option-2", T, "neither rows nor columns: ANTs writes outside its matrix", "ConvertImageSetToMatrix", "2", MASK, A, expect="error")  # fmt: skip
add(f"{T}/empty", T, "an empty mask: nothing, exit 0", "ConvertImageSetToMatrix", "1", gen("metric-nothing"), A, out="o.csv", expect="error")  # fmt: skip
add(f"{T}/odd", T, "a NaN and an infinity", "ConvertImageSetToMatrix", "1", gen("metric-flat"), gen("metric-odd"), out="o.csv")  # fmt: skip
add(f"{T}/samples-image", T, "an image's name for the samples: nothing, exit 0", "RandomlySampleImageSetToCSV", "5", A, expect="error")  # fmt: skip


def _check_eigenvectors(args, outputs, _tmp):
    """ANTS-231: the means and the first two eigenvectors of X Xᵀ for each label, with NumPy."""
    labels = _data(args[4])
    images = np.stack([_data(a) for a in args[5:]])
    good = []
    for label, path in zip((1, 3), outputs, strict=True):
        x = images[:, labels == label]
        table = np.loadtxt(path, delimiter=",")
        vectors = np.linalg.eigh(x @ x.T)[1][:, ::-1][:, :2]
        good.append(np.abs(table[:, 0] - x.mean(1)).max() / 100)
        good.append(np.abs(np.abs(vectors.T @ table[:, 1:]) - np.eye(2)).max())
    return max(good) < 1e-9, f"NumPy: {max(good):.1e}", max(good)


for dim, n, _ in DIMS:
    images = [gen(f"metric-{k}{n}") for k in ("fixed", "moving", "mask")]
    add(f"{T}/eigenvectors-{dim}d", T, "the eigenvectors between three images in each label: ANTs crashes (ANTS-231)", "ConvertImageSetToEigenvectors", "2", gen(f"metric-labels{n}"), *images, dim=dim, out="o", outputs=("oevecs_for_label1.csv", "oevecs_for_label3.csv"), expect="error", fix_expect=_check_eigenvectors)  # fmt: skip


@builder("region-labels")
def _(t):
    """The regions of 40 voxels, as a 2D image of one row."""
    d = np.repeat([1, 2, 3, 4, 0, 6, 6, 1], 5).astype(float)
    d[38:] = 5
    put_series(d[:, None], t)


@builder("region-series")
def _(t):
    """25 time points of 40 voxels, the odd regions with a common course."""
    d = np.random.default_rng(510).normal(size=(25, 40))
    d += np.sin(np.arange(25) / 3)[:, None] * (np.repeat([1, 0, 1, 0, 0, 0, 0, 1], 5))
    put_series(d, t)


L, C = gen("region-labels"), gen("region-series")
for size, what in ((None, "three voxels"), ("0", "none"), ("7", "seven")):
    add(f"{T}/regions-{size or 'default'}", T, f"regions of more than {what}", "TimeSeriesRegionCorr", L, C, *([size] if size else []), dim="2")  # fmt: skip
add(f"{T}/regions-few", T, "no series: nothing, exit 0", "TimeSeriesRegionCorr", L, dim="2", expect="error")  # fmt: skip


@builder("region-one")
def _(t):
    """One region of 40 voxels, called 3."""
    put_series(np.full((40, 1), 3.0), t)


add(f"{T}/canonical-one", T, "TimeSeriesRegionSCCA with one region: zeros", "TimeSeriesRegionSCCA", gen("region-one"), C, dim="2")  # fmt: skip
add(f"{T}/canonical", T, "several regions: ANTs crashes (it reads correlations it never computes)", "TimeSeriesRegionSCCA", L, C, dim="2", expect="error")  # fmt: skip


def _blobs(seed: int, shape, start: int, sigma: float = 2.5) -> np.ndarray:
    """A window of a larger smooth image, in [0, 1]."""
    from scipy.ndimage import gaussian_filter

    d = gaussian_filter(np.random.default_rng(seed).normal(size=[n + 8 for n in shape]), sigma)
    d = (d - d.min()) / (d.max() - d.min())
    return d[tuple(slice(start, start + n) for n in shape)]


UNIT = np.diag([-1.0, 1.0, 1.0, 1.0])
B3, B2, B4 = (44, 42, 40), (70, 64), (12, 11, 10, 8)
for _n, _s, _sigma in (("", B3, 2.5), ("-2d", B2, 2.5), ("-4d", B4, 1.5)):
    _put(f"blobs{_n}", "A smooth image.", functools.partial(_blobs, 511, _s, 4, _sigma), affine=UNIT)  # fmt: skip
    _put(f"blobs-moved{_n}", "The same two voxels further.", functools.partial(lambda s, k: _blobs(511, s, 6, k) * 0.95, _s, _sigma), affine=UNIT)  # fmt: skip


@builder("blobs-dark")
def _(t):
    """The 2D image a thousand times darker."""
    put_series(_blobs(511, B2, 6) * 1e-3, t, affine=UNIT)


K = "blob-detector"
PAIR = ("o.nii.gz", "p.nii.gz")


def blobs(*a, **kw):
    # ANTs' detector crashes with more than one thread (ANTS-60).
    add(*a, ants_threads=1, **kw)


for dim, n in (("3", ""), ("2", "-2d"), ("4", "-4d")):
    a, b = gen(f"blobs{n}"), gen(f"blobs-moved{n}")
    blobs(f"{K}/20-{dim}d", K, "at most 20 blobs", "BlobDetector", a, "20", dim=dim)
    blobs(f"{K}/one-{dim}d", K, "one blob", "BlobDetector", a, "1", dim=dim)
    if dim != "4":
        blobs(f"{K}/pairs-{dim}d", K, "30 blobs of two images, 8 pairs, patches of radius 8", "BlobDetector", a, "30", b, "{out:p.nii.gz}", "8", "8", dim=dim, out="o.nii.gz", outputs=PAIR, stdout=True)  # fmt: skip
        blobs(f"{K}/pairs-many-{dim}d", K, "more pairs than correlations: ANTs repeats the first (ANTS-111)", "BlobDetector", a, "40", b, "{out:p.nii.gz}", "35", "5", "0.1", dim=dim, out="o.nii.gz", outputs=PAIR, stdout=True)  # fmt: skip
        blobs(f"{K}/pairs-none-{dim}d", K, "no number of pairs: two empty images", "BlobDetector", a, "15", b, "{out:p.nii.gz}", dim=dim, out="o.nii.gz", outputs=PAIR, stdout=True)  # fmt: skip
blobs(f"{K}/pairs-4d", K, "4D images", "BlobDetector", gen("blobs-4d"), "10", gen("blobs-moved-4d"), "{out:p.nii.gz}", "5", "2", "0.5", dim="4", out="o.nii.gz", outputs=PAIR, stdout=True, silent_ok=("ANTS-112",))  # fmt: skip
blobs(f"{K}/dark", K, "a second image below 0.01 everywhere: no pair", "BlobDetector", gen("blobs-2d"), "25", gen("blobs-dark"), "{out:p.nii.gz}", "12", "6", dim="2", out="o.nii.gz", outputs=PAIR, stdout=True)  # fmt: skip
blobs(f"{K}/zeros", K, "an image of zeros", "BlobDetector", gen("metric-nothing"), "5")
blobs(f"{K}/no-number", K, "no number of blobs: ANTs aborts", "BlobDetector", gen("blobs"), expect="error")  # fmt: skip
blobs(f"{K}/boldref", K, "a real BOLD reference", "BlobDetector", BOLDREF, "50", tier="standard")


def _landmarks(shape, *at) -> np.ndarray:
    d = np.zeros(shape)
    for k, p in enumerate(at, 1):
        d[p] = k
    return d


for _n, _s, _at in (
    ("-2d", B2, ((12, 12), (50, 15), (30, 30), (15, 48), (52, 50))),
    ("", B3, ((12, 12, 12), (30, 15, 20), (20, 30, 28), (15, 28, 12), (32, 30, 30))),
    ("-4d", B4, ((4, 4, 3, 2), (7, 5, 6, 5), (5, 7, 4, 4))),
):
    _put(f"blobs-landmarks{_n}", "Landmarks in the image.", functools.partial(_landmarks, _s, *_at), affine=UNIT)  # fmt: skip

SEED = "ANTs seeds its generator from the clock"
for dim, n, numbers in (
    ("2", "-2d", ("20", "5", "0.3")),
    ("3", "", ("20", "3", "0.3")),
    ("4", "-4d", ("4", "1", "0.8")),
):
    blobs(f"{K}/match-{dim}d", K, "landmarks looked for in a tenth of another image's voxels (ANTs' seed is the clock's)", "MatchBlobs", gen(f"blobs{n}"), gen(f"blobs-landmarks{n}"), gen(f"blobs-moved{n}"), *numbers, dim=dim, out="o", outputs=("olm1.nii.gz", "olm2.nii.gz", "oconf2.nii.gz"), own_folder=True, undefined_values=SEED, silent_ok=("ANTS-116", "ANTS-234"))  # fmt: skip

P = "landmark-files"
TEXT = "0 0 0 0\n1.5 2.25 -3 1\n4 5 6 2\n-7.123456789 8e10 0.001 -3\n0 0 0 0"
VTK = "# vtk DataFile Version 3.0\nt\nASCII\nDATASET POLYDATA\nPOINTS 3 float\n1 2 3\n4 5 6\n7 8 9.5\n"  # fmt: skip
SCALARS = "\nPOINT_DATA 3\nSCALARS s long 1\nLOOKUP_TABLE default\n1 2 -7\n"
INPUTS = (
    ("text", "p.txt", TEXT, "a text file of four numbers a line"),
    ("newline", "p.txt", TEXT + "\n", "a text file that ends with a new line after its last point"),
    (
        "newline-point",
        "p.txt",
        "1 2 3 4\n5 6 7 8\n",
        "without the zeros of ANTs' files at its end: the last point twice in ANTs (ANTS-62)",
    ),
    ("vtk", "p.vtk", VTK + SCALARS, "a VTK file"),
    ("vtk-bare", "p.vtk", VTK, "a VTK file without labels"),
)
for name, file, text, what in INPUTS:
    for e in ("txt", "vtk"):
        add(f"{P}/{name}-{e}", P, f"{what}, to .{e}", "ConvertLandmarkFile", "{tmp}/" + file, files=((file, text),), out=f"o.{e}")  # fmt: skip
for e in ("txt", "vtk"):
    add(f"{P}/labels-{e}", P, f"a label image, to .{e}", "ConvertLandmarkFile", gen("metric-labels"), out=f"o.{e}")  # fmt: skip
    add(f"{P}/4d-{e}", P, "points of four coordinates: ANTs writes two of them (ANTS-233)", "ConvertLandmarkFile", "{tmp}/p.txt", dim="4", files=(("p.txt", "1 2 3 4 5\n6 7 8 9 10"),), out=f"o.{e}")  # fmt: skip
add(f"{P}/image", P, "to an image: ANTs aborts", "ConvertLandmarkFile", "{tmp}/p.txt", files=(("p.txt", TEXT),), expect="error")  # fmt: skip
add(f"{P}/missing", P, "a file that is not there: ANTs aborts", "ConvertLandmarkFile", "{missing:none.txt}", out="o.txt", expect="error")  # fmt: skip

H = "headers"


def _origin(name: str, doc: str, origin, *, turned: bool = True, odd: bool = False):
    affine = AFFINE.copy() if turned else np.diag([1.5, 1.2, 2.0, 1.0])
    affine[:3, 3] = origin
    _put(name, doc, _odd if odd else functools.partial(_image, 501, S3), affine=affine)


_origin("header-a", "An origin with positive and negative coordinates.", (10, -4, -7))
_origin("header-b", "The opposite origin.", (-10, 4, 7))
_origin("header-zero", "An origin of 0.", (0, 0, 0))
_origin("header-straight", "Straight axes, a NaN and an infinity.", (-10, 4, -7), turned=False, odd=True)  # fmt: skip
FOURS = ("header-a", "header-b", "header-zero", "header-straight")
for x in FOURS:
    for y in FOURS:
        if x != y:
            add(f"{H}/{x[7:]}-{y[7:]}", H, f"{y} repaired by {x}", "CompareHeadersAndImages", gen(x), gen(y))  # fmt: skip
add(f"{H}/sizes", H, "images of two sizes", "CompareHeadersAndImages", A, G)
for dim, n in (("2", "-2d"), ("4", "-4d")):
    add(f"{H}/{dim}d", H, f"-d {dim}", "CompareHeadersAndImages", gen(f"metric-fixed{n}"), gen(f"metric-moving{n}"), dim=dim)  # fmt: skip
for dim, n, _ in DIMS:
    add(f"{H}/print-{dim}d", H, "PH prints nothing in ANTs (ANTS-230)", "PH", gen(f"metric-fixed{n}"), dim=dim, stdout=True, outputs=())  # fmt: skip
add(f"{H}/real", H, "a real T1w against its BOLD reference", "CompareHeadersAndImages", T1_PREP, BOLDREF, tier="standard")  # fmt: skip
metric("real-mask", "a real template and its mask, in 2 mm", NC, MNI_2MM, MNI_2MM, MNI_2MM_MASK)
metric("bold-mask", "a BOLD reference in its mask", MI, BOLDREF, BOLDREF, "32", BOLD_MASK)
