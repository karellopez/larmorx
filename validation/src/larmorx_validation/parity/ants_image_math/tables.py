# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations that make tables of a 4D series: ``TimeSeriesToMatrix``,
``ComputeTimeSeriesLeverage``, ``ThreeTissueConfounds`` and ``CompCorrAuto``."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.parity.ants_image_math.common import BOLD_4D, FUNC, SERIES, TINY, image_math
from larmorx_validation.parity.ants_inputs import AFFINE, builder
from larmorx_validation.parity.ants_programs import AntsCase

CASES: list[AntsCase] = []
SHAPE = (9, 8, 7)


def put_series(d: np.ndarray, target: Path, tr: float = 2.0, affine=AFFINE) -> None:
    """A series with its repetition time."""
    import nibabel as nib

    img = nib.Nifti1Image(d.astype(np.float32), affine)
    img.header.set_xyzt_units("mm", "sec")
    img.set_qform(affine, code=1)
    img.set_sform(affine, code=1)
    # A text, which the operations that write over the image they read keep.
    img.header["descrip"] = b"larmorx parity"
    if d.ndim == 4:
        img.header["pixdim"][4] = tr
    nib.save(img, target)


def _course(seed: int, times: int) -> np.ndarray:
    """Voxels with a mean, a share of a common course and their own noise; some vary ten times more."""
    r = np.random.default_rng(seed)
    d = r.uniform(300, 900, SHAPE)[..., None] + r.normal(0, 8, (*SHAPE, times))
    d += r.uniform(0, 2, SHAPE)[..., None] * 10 * np.sin(np.arange(times) * 0.9)
    d[r.random(SHAPE) < 0.06] *= 1 + 0.2 * np.sin(np.arange(times) * 1.7)
    return d


@builder("tables-series")
def _(t):
    """A series of 12 volumes of 9 x 8 x 7 voxels."""
    put_series(_course(101, 12), t)


@builder("tables-series-flat")
def _(t):
    """A series of 12 volumes that never changes, but for one voxel."""
    d = np.full((*SHAPE, 12), 7.0)
    d[4, 4, 3] += np.arange(12)
    put_series(d, t)


@builder("tables-series-still")
def _(t):
    """The first series with 30 voxels that never change."""
    d = _course(101, 12)
    d.reshape(-1, 12)[100:130] = 250.0
    put_series(d, t)


@builder("tables-segmentation")
def _(t):
    """Labels 0 to 3 on the series' grid."""
    put_series(np.random.default_rng(102).integers(0, 4, SHAPE), t)


@builder("tables-mask")
def _(t):
    """Labels 0 and 1 on the series' grid."""
    put_series(np.random.default_rng(103).integers(0, 2, SHAPE), t)


@builder("tables-fractions")
def _(t):
    """A mask of 0, 0.4, 0.5 and 1."""
    put_series(np.random.default_rng(104).choice([0, 0.4, 0.5, 1], SHAPE), t)


@builder("tables-empty")
def _(t):
    """An empty mask."""
    put_series(np.zeros(SHAPE), t)


S, SEG, MASK = "{gen:tables-series}", "{gen:tables-segmentation}", "{gen:tables-mask}"
STILL = "{gen:tables-series-still}"
BOLD_MASK = "{gen:tables-bold-mask}"


@builder("tables-bold-mask")
def _(t):
    """The brain mask of the real BOLD series without the voxels that never change."""
    import larmorx_testdata as td
    import nibabel as nib

    mask = nib.load(td.get(FUNC + "_space-T1w_desc-brain_mask.nii.gz"))
    bold = nib.load(td.get(FUNC + "_space-T1w_desc-preproc_bold.nii.gz"))
    d = np.asanyarray(mask.dataobj) * (np.ptp(np.asanyarray(bold.dataobj), axis=3) > 0)
    nib.save(nib.Nifti1Image(d.astype(np.uint8), mask.affine, mask.header), t)


def add(cid, category, description, op, *operands, out="o.nii.gz", outputs=("o.csv",), **kw):
    c = image_math(cid, category, description, op, *operands, dim="4", **kw)
    from dataclasses import replace

    CASES.append(
        replace(
            c,
            args=("4", "{out:" + out + "}", *c.args[2:]),
            outputs=tuple("{out:" + o + "}" for o in outputs),
        )
    )


def _table(path: Path) -> tuple[list[str], np.ndarray]:
    lines = Path(path).read_text(encoding="utf-8").splitlines()
    return lines[0].split(","), np.array([[float(v) for v in r.split(",")] for r in lines[1:]])


def _data(path: str) -> np.ndarray:
    import nibabel as nib

    return np.asanyarray(nib.load(path).dataobj).astype(np.float64)


def _close(got, expected, what: str, rtol: float = 1e-5):
    worst = float(np.abs(got - expected).max() / max(np.abs(expected).max(), 1e-30))
    return worst < rtol, f"{what}: max |diff| {worst:.1e} of the largest", worst


def expect_leverage(k: int):
    """ANTS-196: the k/2 volumes on both sides of each, computed with NumPy."""
    import functools

    return functools.partial(_check_leverage, k)


def _check_leverage(k: int, args, outputs, _tmp):
    d = _data(args[3]).reshape(-1, _data(args[3]).shape[3])
    raw = (np.abs(d - d.mean(1, keepdims=True)) / d.shape[1]).sum(0)
    out = []
    for t in range(len(raw)):
        others = [j for j in range(max(0, t - k // 2), min(len(raw), t + k // 2 + 1)) if j != t]
        out.append(np.abs(raw[t] - raw[others]).mean() / raw[t] if others and raw[t] else 0.0)
    _, got = _table(outputs[0])
    return _close(got, np.stack([raw, out], 1), "the leverage with NumPy")


M = "series-matrix"
add(f"{M}/mask", M, "a mask with fractions (0.5 and more is inside)", "TimeSeriesToMatrix", S, "{gen:tables-fractions}", out="o.csv")  # fmt: skip
add(f"{M}/two-dots", M, "a name with another dot: ANTs takes the extension from the first one and writes nothing (ANTS-194)", "TimeSeriesToMatrix", S, MASK, out="run-1.bold.csv", outputs=("run-1.bold.csv",), expect="error")  # fmt: skip
add(f"{M}/image", M, "the matrix as an image: a column per volume", "TimeSeriesToMatrix", S, "{gen:tables-fractions}", out="o.mha")  # fmt: skip
add(f"{M}/other-extension", M, "neither .csv nor .mha: nothing is written, exit 0", "TimeSeriesToMatrix", S, MASK, out="o.txt", outputs=("o.txt",), expect="error")  # fmt: skip
add(f"{M}/empty-mask", M, "an empty mask: nothing is written, exit 0", "TimeSeriesToMatrix", S, "{gen:tables-empty}", out="o.csv", expect="error")  # fmt: skip
add(f"{M}/oblique", M, "an oblique series in a mask of fractions", "TimeSeriesToMatrix", SERIES, "{gen:series-mask}", out="o.csv")  # fmt: skip

L = "series-leverage"
for k in (1, 2, 4, 5, 40):
    add(f"{L}/k-{k}", L, f"{k} neighbours: ANTs leaves out the last one (ANTS-196)", "ComputeTimeSeriesLeverage", S, str(k), out="o.csv", fix_expect=expect_leverage(k))  # fmt: skip
add(f"{L}/flat", L, "a series where one voxel changes", "ComputeTimeSeriesLeverage", "{gen:tables-series-flat}", "4", out="o.csv", fix_expect=expect_leverage(4))  # fmt: skip
add(f"{L}/no-k", L, "no number of neighbours: ANTs aborts", "ComputeTimeSeriesLeverage", S, out="o.csv", expect="error")  # fmt: skip
add(f"{L}/bold", L, "a real BOLD series", "ComputeTimeSeriesLeverage", BOLD_4D, "4", out="o.csv", tier="standard")  # fmt: skip

T, C = "three-tissues", ("o_compcorr.csv",)
add(f"{T}/labels", T, "CSF 1, white matter 3", "ThreeTissueConfounds", S, SEG, "1", "3", outputs=C)
add(f"{T}/defaults", T, "CSF 3, white matter 1 by default", "ThreeTissueConfounds", S, SEG, outputs=C)  # fmt: skip
add(f"{T}/no-csf", T, "no voxel of the CSF's label: ANTs writes outside its memory and crashes", "ThreeTissueConfounds", S, SEG, "7", "2", outputs=C, expect="error")  # fmt: skip
add(f"{T}/no-white-matter", T, "no voxel of the white matter's label: nothing is written, exit 0", "ThreeTissueConfounds", S, SEG, "1", "9", outputs=C, expect="error")  # fmt: skip
add(f"{T}/smaller-labels", T, "labels of 4 x 4 x 4 voxels (ANTS-07)", "ThreeTissueConfounds", SERIES, TINY, "1", "1", outputs=C, expect="error")  # fmt: skip

A = "comp-corr"
FILES = ("o_compcorr.csv", "o_corrected.nii.gz", "o_variance.nii.gz")
add(f"{A}/default", A, "four components of the most variable voxels", "CompCorrAuto", S, MASK, outputs=FILES)  # fmt: skip
add(f"{A}/two", A, "two components", "CompCorrAuto", S, MASK, "2", outputs=FILES)
add(f"{A}/other-labels", A, "labels 0 to 3: ANTs writes them outside its memory (ANTS-204)", "CompCorrAuto", S, SEG, "2", outputs=FILES, expect="error")  # fmt: skip
add(f"{A}/still-voxels", A, "voxels that never change: random numbers in ANTs (ANTS-204)", "CompCorrAuto", STILL, MASK, "2", outputs=FILES, undefined_values="30 voxels are random numbers seeded by the clock", silent_ok=("ANTS-204",))  # fmt: skip
add(f"{A}/no-brain", A, "no voxel of label 1: nothing is written, exit 0", "CompCorrAuto", S, "{gen:tables-empty}", outputs=FILES, expect="error")  # fmt: skip
add(f"{A}/bold", A, "a real BOLD series in its brain mask", "CompCorrAuto", BOLD_4D, BOLD_MASK, outputs=FILES, tier="standard")  # fmt: skip
