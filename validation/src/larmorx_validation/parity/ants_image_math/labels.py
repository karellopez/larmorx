# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on label images: ``LabelStats``, ``ROIStatistics``, ``LabelThickness``,
``LabelSurfaceArea``, ``DiceAndMinDistSum``, ``RemoveLabelInterfaces``,
``EnumerateLabelInterfaces``, ``ClusterThresholdVariate``, ``STAPLE``, ``CorrelationVoting``,
``Check3TissueLabeling`` and ``PureTissueN4WeightMask``."""

from __future__ import annotations

import functools
from dataclasses import replace

import numpy as np

from larmorx_validation.parity.ants_image_math.common import (
    CSF,
    GM,
    SLICE,
    T1_PREP,
    WM,
    F,
    image_math,
)
from larmorx_validation.parity.ants_image_math.tables import _close, _data, put_series
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []
SHAPE = (18, 16, 12)
#: Voxels of 1.2 x 0.9 x 2 mm on the shared oblique axes.
GRID = AFFINE @ np.diag([1.2, 0.9, 2.0, 1.0]) if np.allclose(AFFINE[3], [0, 0, 0, 1]) else AFFINE
ASEG = "{in:" + F + "/anat/sub-01_desc-aseg_dseg.nii.gz}"
DSEG = "{in:" + F + "/anat/sub-01_dseg.nii.gz}"


def _regions(seed: int, shape=SHAPE, n: int = 5, shift: float = 0.0) -> np.ndarray:
    """Labels 0 to n - 1: the nearest of a few points (0 is one of them, and a frame around)."""
    r = np.random.default_rng(seed)
    points = r.uniform(0, 1, (3 * n, len(shape))) * shape
    index = np.stack(np.indices(shape), -1).reshape(-1, 1, len(shape))
    near = ((index + shift - points) ** 2).sum(-1).argmin(1) % n
    d = near.reshape(shape)
    frame = np.zeros(shape, bool)
    frame[tuple(slice(2, -2) for _ in shape)] = True
    return np.where(frame, d, 0)


def _put(name: str, doc: str, make, affine=AFFINE):
    @builder(name)
    def build(t):
        put_series(make(), t, affine=affine)

    build.__doc__ = doc


_put("regions-a", "Five regions.", lambda: _regions(201))
_put("regions-b", "The same regions, moved by 0.7 voxels.", lambda: _regions(201, shift=0.7))
_put("regions-c", "The same regions, moved by -1.1 voxels.", lambda: _regions(201, shift=-1.1))
_put("regions-flat-a", "Regions of a 2D image.", lambda: _regions(202, (24, 20)))
_put("regions-flat-b", "The same, moved.", lambda: _regions(202, (24, 20), shift=0.8))
_put("regions-flat-c", "The same, moved back.", lambda: _regions(202, (24, 20), shift=-0.8))
_put("regions-4d", "Regions of a 4D image.", lambda: _regions(203, (9, 8, 8, 6)))
_put("regions-4d-b", "The same, moved.", lambda: _regions(203, (9, 8, 8, 6), shift=0.6))
_put("regions-fractions", "Labels with fractions, some below 0.", lambda: _regions(201) * 0.75 - 0.75)  # fmt: skip
_put("regions-gap", "Regions without the label 2.", lambda: np.where(_regions(201) == 2, 0, _regions(201)))  # fmt: skip
_put("regions-none", "No label.", lambda: np.zeros(SHAPE))


def _values(seed: int, shape=SHAPE) -> np.ndarray:
    r = np.random.default_rng(seed)
    d = r.normal(80, 30, shape) + 10 * _regions(201 if shape == SHAPE else 202, shape)
    d[r.random(shape) < 0.05] = 0
    return d


_put("label-values", "Values on the regions' grid, some of them 0.", lambda: _values(211))
_put("label-values-b", "Other values.", lambda: _values(212))
_put("label-values-c", "Other values.", lambda: _values(213))
_put("label-values-flat", "Values of a 2D image.", lambda: _values(214, (24, 20)))
_put("label-values-flat-b", "Other values of a 2D image.", lambda: _values(215, (24, 20)))
_put("label-values-constant", "A constant image.", lambda: np.full(SHAPE, 5.0))


def _clusters() -> np.ndarray:
    d = np.zeros(SHAPE)
    d[2:4, 2:4, 2:4] = 3.5  # 8 voxels
    d[7:10, 2:5, 2:5] = -2  # 27
    d[2:5, 8:11, 2:5] = 1  # 27, and the corner of the next one
    d[5:9, 11:15, 5:9] = 7  # 64
    d[14, 10, 8] = 4  # 1
    return d


_put("label-clusters", "Clusters of 1, 8, 27, 27 and 64 voxels.", _clusters)
_put("label-cluster-mask", "A mask without the last columns.", lambda: (np.indices(SHAPE)[0] < 12) * 1.0)  # fmt: skip

A, B, C = "{gen:regions-a}", "{gen:regions-b}", "{gen:regions-c}"
FA, FB, FC = "{gen:regions-flat-a}", "{gen:regions-flat-b}", "{gen:regions-flat-c}"
D4, D4B = "{gen:regions-4d}", "{gen:regions-4d-b}"
V, VB, VC = "{gen:label-values}", "{gen:label-values-b}", "{gen:label-values-c}"
VF = "{gen:label-values-flat}"
NONE = "{gen:regions-none}"


def add(cid, category, description, op, *operands, out=None, outputs=None, cases=CASES, **kw):
    c = image_math(cid, category, description, op, *operands, **kw)
    if out:
        outputs = (out,) if outputs is None else outputs
        outputs = tuple("{out:" + o + "}" for o in outputs)
        c = replace(c, args=(c.args[0], "{out:" + out + "}", *c.args[2:]), outputs=outputs)
    elif outputs is not None:
        c = replace(c, outputs=outputs)
    cases.append(c)


L = "label-stats"
add(f"{L}/values", L, "volumes, masses and positions", "LabelStats", A, V, out="o.txt")
add(f"{L}/no-values", L, "without values: masses of 0", "LabelStats", A, out="o.txt")
add(f"{L}/fractions", L, "labels with fractions, below 0 too", "LabelStats", "{gen:regions-fractions}", V, out="o.txt")  # fmt: skip
add(f"{L}/2d", L, "a 2D image", "LabelStats", FA, VF, dim="2", out="o.txt")
add(f"{L}/4d", L, "a 4D image", "LabelStats", D4, D4B, dim="4", out="o.txt")
add(f"{L}/none", L, "no label: the header alone", "LabelStats", NONE, V, out="o.txt")
add(f"{L}/aseg", L, "FreeSurfer's segmentation of a real T1w: float sums (ANTS-206)", "LabelStats", ASEG, T1_PREP, out="o.txt", tier="standard")  # fmt: skip

R = "roi-statistics"
NAMES = (("names.txt", "One\nTwo Three\n  Four\n"),)
add(f"{R}/values", R, "four named regions", "ROIStatistics", "{tmp}/names.txt", A, V, files=NAMES, out="o.csv")  # fmt: skip
add(f"{R}/no-values", R, "without values: the labels themselves", "ROIStatistics", "{tmp}/names.txt", A, files=NAMES, out="o.csv")  # fmt: skip
add(f"{R}/few-names", R, "two names for four regions", "ROIStatistics", "{tmp}/names.txt", A, V, files=(("names.txt", "One Two"),), out="o.csv")  # fmt: skip
add(f"{R}/gap", R, "a region without a voxel: 0/0", "ROIStatistics", "{tmp}/names.txt", "{gen:regions-gap}", V, files=NAMES, out="o.csv")  # fmt: skip
add(f"{R}/no-file", R, "no file of names: the header alone", "ROIStatistics", "{missing:names.txt}", A, V, out="o.csv")  # fmt: skip
add(f"{R}/2d", R, "a 2D image", "ROIStatistics", "{tmp}/names.txt", FA, VF, files=NAMES, dim="2", out="o.csv")  # fmt: skip
add(f"{R}/4d", R, "a 4D image", "ROIStatistics", "{tmp}/names.txt", D4, D4B, files=NAMES, dim="4", out="o.csv")  # fmt: skip
add(f"{R}/no-image", R, "without an image: ANTs prints its usage and aborts", "ROIStatistics", "{tmp}/names.txt", files=NAMES, stdout=True, expect="error")  # fmt: skip


def _check_thickness(args, outputs, _tmp):
    """ANTS-207: twice the volume over the border's voxels, times the voxels' size, with NumPy."""
    import nibabel as nib
    from scipy import ndimage

    img = nib.load(args[3])
    d = np.asanyarray(img.dataobj).astype(int)
    size = float(np.prod(img.header.get_zooms())) ** (1 / d.ndim)
    zero = ndimage.minimum_filter(d, 3, mode="nearest") == 0
    face = ndimage.grey_erosion(d, footprint=ndimage.generate_binary_structure(d.ndim, 2), mode="constant", cval=10**6)  # fmt: skip
    border = zero & (d > face)
    out = np.zeros(d.shape)
    for k in range(1, d.max() + 1):
        at = d == k
        out[at] = 2 * at.sum() / (at & border).sum() * size if (at & border).any() else size
    return _close(_data(outputs[0]), out, "NumPy")


T = "label-thickness"
for name, image, dim in (("3d", A, "3"), ("2d", FA, "2"), ("4d", D4, "4")):
    add(f"{T}/{name}", T, f"five regions that touch (-d {dim}): ANTs counts border voxels for other labels (ANTS-207)", "LabelThickness", image, dim=dim, fix_expect=_check_thickness)  # fmt: skip
add(f"{T}/dseg", T, "a real tissue segmentation", "LabelThickness", DSEG, tier="standard")

S = "label-surface"
add(f"{S}/default", S, "a radius of 1", "LabelSurfaceArea", A)
add(f"{S}/radius-2", S, "a radius of 2", "LabelSurfaceArea", A, "2")
add(f"{S}/2d", S, "a 2D image", "LabelSurfaceArea", FA, "3", dim="2")
add(f"{S}/4d", S, "a 4D image", "LabelSurfaceArea", D4, dim="4")

O = "label-overlap"  # noqa: E741
FILES = ("o.txt", "o.txt.csv", "omds.nii.gz", "odice.nii.gz")
add(f"{O}/dice", O, "the overlaps of two segmentations", "DiceAndMinDistSum", A, B, out="o.txt", outputs=FILES)  # fmt: skip
add(f"{O}/distances", O, "with the distances and their image", "DiceAndMinDistSum", A, B, "{out:d.nii.gz}", out="o.txt", outputs=(*FILES, "d.nii.gz"))  # fmt: skip
add(f"{O}/2d", O, "2D images", "DiceAndMinDistSum", FA, FB, "{out:d.nii.gz}", dim="2", out="o.txt", outputs=(*FILES, "d.nii.gz"))  # fmt: skip
add(f"{O}/4d", O, "4D images", "DiceAndMinDistSum", D4, D4B, "{out:d.nii.gz}", dim="4", out="o.txt", outputs=(*FILES, "d.nii.gz"))  # fmt: skip
add(f"{O}/missing-label", O, "a label only one of them has", "DiceAndMinDistSum", A, "{gen:regions-gap}", out="o.txt", outputs=FILES)  # fmt: skip
add(f"{O}/fractions", O, "labels with fractions and below 0", "DiceAndMinDistSum", "{gen:regions-fractions}", "{gen:regions-fractions}", out="o.txt", outputs=FILES)  # fmt: skip
add(f"{O}/nothing-shared", O, "no label in both: no table", "DiceAndMinDistSum", A, NONE, out="o.txt", outputs=("o.txt", "omds.nii.gz", "odice.nii.gz"))  # fmt: skip
add(f"{O}/one-image", O, "one image: ANTs crashes", "DiceAndMinDistSum", A, out="o.txt", expect="error")  # fmt: skip


def _check_interfaces(args, outputs, _tmp):
    """ANTS-208: 0 wherever another label above 0 is a neighbour, with NumPy."""
    d = _data(args[3])
    pad = np.pad(d, 1, mode="edge")
    out = d.copy()
    for o in np.ndindex(*(3,) * d.ndim):
        q = pad[tuple(slice(i, i + n) for i, n in zip(o, d.shape, strict=True))]
        out[(d > 0) & (q > 0) & (q != d)] = 0
    return _close(_data(outputs[0]), out, "NumPy")


I = "label-interfaces"  # noqa: E741
for name, image, dim in (("3d", A, "3"), ("2d", FA, "2"), ("4d", D4, "4")):
    add(f"{I}/remove-{name}", I, f"-d {dim}: ANTs removes only one side of each interface (ANTS-208)", "RemoveLabelInterfaces", image, dim=dim, fix_expect=_check_interfaces)  # fmt: skip
add(f"{I}/enumerate", I, "an output in a folder: ANTs writes it, then aborts (ANTS-211)", "EnumerateLabelInterfaces", A, "{out:colors.nii.gz}", expect="error")  # fmt: skip

K = "cluster-threshold"
W, M = "{gen:label-clusters}", "{gen:label-cluster-mask}"
add(f"{K}/27", K, "clusters of exactly the smallest size, which ANTs removes too (ANTS-210)", "ClusterThresholdVariate", W, M, "27")  # fmt: skip
add(f"{K}/9", K, "a size no cluster has", "ClusterThresholdVariate", W, M, "9")
add(f"{K}/default", K, "50 voxels by default", "ClusterThresholdVariate", W, M)
add(f"{K}/all-smaller", K, "more than any cluster has: the largest stays", "ClusterThresholdVariate", W, M, "1000")  # fmt: skip
add(f"{K}/2d", K, "a 2D image", "ClusterThresholdVariate", FA, FB, "20", dim="2")

P = "staple"
NUMBERED = tuple(f"o000{k}.nii.gz" for k in range(1, 5))
add(f"{P}/three", P, "three segmentations", "STAPLE", "0.5", A, B, C, out="o.nii.gz", outputs=NUMBERED)  # fmt: skip
add(f"{P}/confidence", P, "a confidence weight of 1", "STAPLE", "1", A, B, C, out="o.nii.gz", outputs=NUMBERED)  # fmt: skip
add(f"{P}/2d", P, "2D segmentations", "STAPLE", "0.5", FA, FB, FC, dim="2", out="o.nii.gz", outputs=NUMBERED)  # fmt: skip
add(f"{P}/gap", P, "a label nobody drew: NaN in ANTs (ANTS-195)", "STAPLE", "0.5", "{gen:regions-gap}", "{gen:regions-gap}", out="o.nii.gz", outputs=NUMBERED)  # fmt: skip
add(f"{P}/other-size", P, "segmentations of two sizes: ITK throws", "STAPLE", "0.5", A, "{gen:tables-segmentation}", out="o.nii.gz", outputs=NUMBERED, expect="error")  # fmt: skip

G = "correlation-voting"


def _check_votes(radius: int, n: int, args, outputs, _tmp):
    """ANTS-209: the label with the largest sum of absolute correlations, with NumPy."""
    target, images = _data(args[3]), [_data(a) for a in args[4 : 4 + n]]
    labels = np.stack([_data(a) for a in args[4 + n : 4 + 2 * n]]).astype(int)
    out = labels[0].copy()
    for at in zip(*np.nonzero((labels != labels[0]).any(0)), strict=True):
        box = tuple(slice(max(0, i - radius), i + radius + 1) for i in at)
        votes = np.zeros(labels.max() + 1)
        for image, label in zip(images, labels[(slice(None), *at)], strict=True):
            votes[label] += abs(np.corrcoef(target[box].ravel(), image[box].ravel())[0, 1])
        out[at] = votes.argmax()
    wrong = int((_data(outputs[0]).astype(int) != out).sum())
    return wrong == 0, f"{wrong} voxels differ from NumPy's correlations", wrong


add(f"{G}/three", G, "three images, a radius of 2: ANTs leaves a product out (ANTS-209)", "CorrelationVoting", V, V, VB, VC, A, B, C, "2", fix_expect=functools.partial(_check_votes, 2, 3))  # fmt: skip
add(f"{G}/default-radius", G, "a radius of 5 by default", "CorrelationVoting", VB, V, VC, A, B)
add(f"{G}/2d", G, "2D images", "CorrelationVoting", VF, VF, "{gen:label-values-flat-b}", FA, FB, "3", dim="2")  # fmt: skip
add(f"{G}/constant", G, "a constant image: ANTs divides by 0 and its label wins (ANTS-209)", "CorrelationVoting", V, "{gen:label-values-constant}", "{gen:label-values-constant}", A, B, "1")  # fmt: skip

Q = "tissue-order"


def _posterior(k: int) -> np.ndarray:
    return np.random.default_rng(220 + k).uniform(0, 1, SHAPE) + k


def _prior(k: int) -> np.ndarray:
    """The prior of tissue k: 0.8 in region k of the regions below, 0.1 elsewhere."""
    return np.where(_regions(204, n=4) == k, 0.8, 0.1)


for _k in (1, 2, 3):
    _put(f"tissue-prior-{_k}", "A tissue's prior.", functools.partial(_prior, _k))
    _put(f"tissue-posterior-{_k}", "A tissue's posterior.", functools.partial(_posterior, _k))


def _check_order(names: tuple[int, int, int], args, outputs, _tmp):
    """ANTS-212: the regions as the priors have them, each posterior under its tissue's number."""
    good = [np.array_equal(_data(outputs[0]), _regions(204, n=4))]
    for k in (1, 2, 3):
        # Region k was called names[k - 1], so its posterior is the one of that number.
        good.append(np.allclose(_data(outputs[k]), _posterior(names[k - 1]).astype("f4")))
    return all(good), f"the labels and the three posteriors: {good}", None


#: Every order of the three labels: region k of the priors is called names[k - 1].
for names in ((1, 2, 3), (1, 3, 2), (2, 1, 3), (3, 2, 1), (2, 3, 1), (3, 1, 2)):
    word = "".join(map(str, names))
    _put(f"tissue-labels-{word}", f"The regions called {word}.", functools.partial(lambda n: np.array([0, *n])[_regions(204, n=4)], names))  # fmt: skip
    posteriors = tuple(f"p{k}.nii.gz" for k in (1, 2, 3))
    c = image_math(f"{Q}/{word}", Q, f"the tissues called {word}, the priors 123 (ANTS-212: ANTs mixes three posteriors up, and leaves the labels when the first one stays)", "Check3TissueLabeling", *(f"{{gen:tissue-prior-{k}}}" for k in (1, 2, 3)), *(f"{{out:{p}}}" for p in posteriors))  # fmt: skip
    CASES.append(
        replace(
            c,
            args=(c.args[0], "{out:o.nii.gz}", *c.args[2:]),
            outputs=tuple(f"{{out:{p}}}" for p in ("o.nii.gz", *posteriors)),
            copies=(
                ("o.nii.gz", f"{{gen:tissue-labels-{word}}}"),
                *((p, f"{{gen:tissue-posterior-{k}}}") for k, p in enumerate(posteriors, 1)),
            ),
            fix_expect=functools.partial(_check_order, names),
        )
    )
add(f"{Q}/few-operands", Q, "two priors: nothing is written, exit 0", "Check3TissueLabeling", V, VB, expect="error")  # fmt: skip

N4 = "pure-tissue"
add(f"{N4}/three", N4, "three probabilities", "PureTissueN4WeightMask", "{gen:tissue-prior-1}", "{gen:tissue-prior-2}", "{gen:gm-probseg-small}")  # fmt: skip
add(f"{N4}/one", N4, "one probability: itself", "PureTissueN4WeightMask", "{gen:tissue-prior-1}")
add(f"{N4}/2d", N4, "2D images", "PureTissueN4WeightMask", SLICE, SLICE, dim="2")
add(f"{N4}/real", N4, "a real T1w's tissue maps", "PureTissueN4WeightMask", GM, WM, CSF, tier="standard")  # fmt: skip
_put("gm-probseg-small", "A probability.", lambda: np.random.default_rng(230).uniform(0, 1, SHAPE))

# The dimensions no other case has (2026-12-24, from the completeness table).
FOUR, FLAT = (9, 8, 8, 6), (24, 20)
_put("label-values-4d", "Values of a 4D image.", lambda: _values(241, FOUR))
_put("label-values-4d-b", "Other values of a 4D image.", lambda: _values(242, FOUR))
for _k in (1, 2):
    _put(f"probability-4d-{_k}", "A 4D probability.", functools.partial(lambda s: np.random.default_rng(s).uniform(0, 1, FOUR), 243 + _k))  # fmt: skip
for _k in (1, 2, 3):
    _put(f"tissue-prior-flat-{_k}", "A tissue's prior in 2D.", functools.partial(lambda k: np.where(_regions(204, FLAT, n=4) == k, 0.8, 0.1), _k))  # fmt: skip
    _put(f"tissue-posterior-flat-{_k}", "A tissue's posterior in 2D.", functools.partial(lambda k: np.random.default_rng(250 + k).uniform(0, 1, FLAT) + k, _k))  # fmt: skip
_put("tissue-labels-flat", "The 2D regions called 213.", lambda: np.array([0, 2, 1, 3])[_regions(204, FLAT, n=4)])  # fmt: skip
A4, B4 = "{gen:regions-4d}", "{gen:regions-4d-b}"
V4, W4 = "{gen:label-values-4d}", "{gen:label-values-4d-b}"
add(f"{K}/4d", K, "a 4D image", "ClusterThresholdVariate", A4, B4, "10", dim="4")
add(f"{G}/4d", G, "4D images", "CorrelationVoting", V4, W4, V4, A4, B4, "1", dim="4")
add(f"{N4}/4d", N4, "4D images", "PureTissueN4WeightMask", "{gen:probability-4d-1}", "{gen:probability-4d-2}", dim="4")  # fmt: skip
_files = tuple(f"p{k}.nii.gz" for k in (1, 2, 3))
_c = image_math(f"{Q}/2d", Q, "2D images", "Check3TissueLabeling", *(f"{{gen:tissue-prior-flat-{k}}}" for k in (1, 2, 3)), *(f"{{out:{p}}}" for p in _files), dim="2")  # fmt: skip
CASES.append(
    replace(
        _c,
        args=(_c.args[0], "{out:o.nii.gz}", *_c.args[2:]),
        outputs=tuple(f"{{out:{p}}}" for p in ("o.nii.gz", *_files)),
        copies=(
            ("o.nii.gz", "{gen:tissue-labels-flat}"),
            *((p, f"{{gen:tissue-posterior-flat-{k}}}") for k, p in enumerate(_files, 1)),
        ),
    )
)
