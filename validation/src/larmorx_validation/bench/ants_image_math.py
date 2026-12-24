# SPDX-License-Identifier: Apache-2.0
"""Benchmarks of ImageMath's operations on values, grids, time series and labels (``PValueImage``,
``HistogramMatch``, ``NeighborhoodStats``, ``Project``, ``Translate``, ``stack``,
``TimeSeriesMask``, ``CompCorrAuto``, ``LabelStats``, ``STAPLE``, ...), and of antsApplyTransforms on
vectors and tensors: larmorx against ANTs 2.6.5's own binary, with the harness of
:mod:`larmorx_validation.bench.ants_programs` (same timing rules)."""

from __future__ import annotations

import argparse

import numpy as np

from larmorx_validation.bench.ants_programs import Job, run_suite
from larmorx_validation.parity.ants_image_math.common import (
    BOLD_4D,
    GM,
    T1_MASK,
    T1_PREP,
    T1_RAW,
    WM,
)
from larmorx_validation.parity.ants_image_math.labels import ASEG, DSEG
from larmorx_validation.parity.ants_inputs import builder


def _job(what: str, op: str, *operands: str, dim: str = "3", quick: bool = True) -> Job:
    return Job(f"ImageMath {op}, {what}", "ImageMath", (dim, "{out}", op, *operands), quick=quick)


BENCH_SHAPE = (128, 144, 112)


def _put(data: np.ndarray, target, intent: int) -> None:
    import nibabel as nib

    img = nib.Nifti1Image(data.astype(np.float32), np.diag([1.5, 1.5, 1.5, 1.0]))
    img.header["intent_code"] = intent
    nib.save(img, target)


@builder("bench-vectors")
def _(t):
    """A smooth field of vectors, up to 2 mm."""
    i, j, k = np.indices(BENCH_SHAPE) / 15
    _put(np.stack([2 * np.sin(j), 1.5 * np.cos(k), np.sin(i + k)], -1)[..., None, :], t, 1007)


@builder("bench-tensors")
def _(t):
    """Diffusion tensors turning slowly, half of the voxels background."""
    i, j, _k = np.indices(BENCH_SHAPE) / 15
    a, b = np.cos(i + j) * 1e-3, np.sin(i + j) * 1e-3
    d = np.stack([a * a, a * b, b * b, 0 * a, 0 * a, 0 * a], -1) * 1.2e3
    d[..., (0, 2, 5)] += 4e-4
    d[: BENCH_SHAPE[0] // 2] = 0
    _put(d[..., None, :], t, 1005)


def _apply(what: str, kind: str, image: str) -> Job:
    reference = (
        "-r",
        image,
        "-o",
        "{out}",
        "-t",
        "{gen:bench-vectors}",
        "-t",
        "{gen:bench-vectors}",
    )
    args = ("-d", "3", "-e", kind, "-i", image, *reference)
    return Job(f"antsApplyTransforms -e {kind}, {what}", "antsApplyTransforms", args)


T1W = "raw T1w ds000005 (160x192x192 int16)"
#: The benchmark jobs; add new ones here.
JOBS: list[Job] = [
    _job(T1W, "Byte", T1_RAW, quick=False),
    _job("20 degrees of freedom, " + T1W, "PValueImage", T1_RAW, "20"),
    _job("alpha 60, beta 300, " + T1W, "SigmoidImage", T1_RAW, "60", "300", quick=False),
    _job("raw to preprocessed T1w", "HistogramMatch", T1_RAW, T1_PREP, "1024", "7", "1"),
    _job("the mean in a radius of 1, " + T1W, "NeighborhoodStats", T1_RAW, "0", "1"),
    _job("the entropy in a radius of 2, " + T1W, "NeighborhoodStats", T1_RAW, "7", "2"),
    _job("a radius of 2, two tissue maps", "CorrelationUpdate", GM, WM, "2"),
    _job("three copies of a mask", "MajorityVoting", T1_MASK, T1_MASK, T1_MASK),
    _job("the maximum along z, " + T1W, "Project", T1_RAW, "2", "1", quick=False),
    _job("a shift in mm, " + T1W, "Translate", T1_RAW, "1.3", "-2.1", "0.7"),
    _job(T1W, "TriPlanarView", T1_RAW, quick=False),
    _job("two T1w", "stack", T1_RAW, T1_RAW, quick=False),
    _job("a BOLD series, 28 MB gzipped", "AverageOverDimension", BOLD_4D, "3", dim="4"),
    _job(
        "a BOLD series, 28 MB gzipped",
        "TimeSeriesSimpleSubtraction",
        BOLD_4D,
        "1",
        dim="4",
        quick=False,
    ),
    # Tables, perfusion and labels, and antsApplyTransforms' other kinds of images (2026-12-24).
    _job("a BOLD series in its mask", "CompCorrAuto", BOLD_4D, "{gen:tables-bold-mask}", dim="4"),
    _job(
        "linearly, a BOLD series", "TimeSeriesInterpolationSubtraction", BOLD_4D, "linear", dim="4"
    ),
    _job("aseg over the T1w", "LabelStats", ASEG, T1_PREP),
    _job("aseg", "LabelThickness", ASEG),
    _job("aseg with itself, distances too", "DiceAndMinDistSum", DSEG, DSEG, "{out}d.nii"),
    _job("three copies of a mask", "STAPLE", "0.5", T1_MASK, T1_MASK, T1_MASK),
    _job("the T1w, two segmentations", "CorrelationVoting", T1_PREP, T1_PREP, GM, DSEG, ASEG, "1"),
    _apply("vectors (128x144x112) through a field, twice", "6", "{gen:bench-vectors}"),
    _apply("tensors (128x144x112) through a field, twice", "2", "{gen:bench-tensors}"),
]

TITLE = "ImageMath's operations on values, grids and time series"

NOTES = [
    "- **NeighborhoodStats**: both keep the sorted counts of the box and move them along; ITK in "
    "a tree per histogram, copied at the start of every line and slice, larmorx in one sorted "
    "list per row, with the one statistic asked for instead of all eight.",
    "- **PValueImage**: SLATEC's incomplete beta function for every voxel, the same in both; "
    "ANTs runs it on one thread.",
    "- **HistogramMatch, Translate, CorrelationUpdate**: the same passes; ANTs runs "
    "CorrelationUpdate, the voting and the statistics in one thread.",
    "- The others are copies and sums: reading the gzipped input and writing the output dominate.",
]


def main(args: argparse.Namespace) -> int:
    return run_suite(args, "ants-image-math", JOBS, TITLE, NOTES)
