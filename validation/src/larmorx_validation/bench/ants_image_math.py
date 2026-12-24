# SPDX-License-Identifier: Apache-2.0
"""Benchmarks of ImageMath's operations on values, grids and time series (``PValueImage``,
``HistogramMatch``, ``NeighborhoodStats``, ``Project``, ``Translate``, ``stack``,
``TimeSeriesMask``, ...): larmorx against ANTs 2.6.5's own binary, with the harness of
:mod:`larmorx_validation.bench.ants_programs` (same timing rules)."""

from __future__ import annotations

import argparse

from larmorx_validation.bench.ants_programs import Job, run_suite
from larmorx_validation.parity.ants_image_math.common import (
    BOLD_4D,
    GM,
    T1_MASK,
    T1_PREP,
    T1_RAW,
    WM,
)


def _job(what: str, op: str, *operands: str, dim: str = "3", quick: bool = True) -> Job:
    return Job(f"ImageMath {op}, {what}", "ImageMath", (dim, "{out}", op, *operands), quick=quick)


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
