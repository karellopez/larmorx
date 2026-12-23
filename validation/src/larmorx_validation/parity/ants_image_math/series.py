# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations on 4D time series: ``nvols``, ``TimeSeriesMask``,
``TimeSeriesAssemble``, ``TimeSeriesDisassemble``, ``TimeSeriesSubset``,
``TimeSeriesSimpleSubtraction``, ``SplitAlternatingTimeSeries``, ``AverageOverDimension`` and
``PCASLQuantifyCBF``."""

from __future__ import annotations

from dataclasses import replace

from larmorx_validation.parity import known_results as known
from larmorx_validation.parity.ants_image_math.common import (
    BOLD_4D,
    HEAD,
    LARGER,
    MASK,
    SERIES,
    TINY,
    image_math,
)
from larmorx_validation.parity.ants_programs import AntsCase

VOLUME_MASK = "{gen:series-mask}"
SHORT = "{gen:series-4d-short}"
SAGITTAL_4D = "{gen:sagittal-4d}"
ONE = "{gen:series-4d-one}"

CASES: list[AntsCase] = []


def add(*args, **kw):
    CASES.append(image_math(*args, dim="4", **kw))


def numbered(*args, numbers, **kw):
    """A case that writes ``o<number>.nii.gz`` for each of ``numbers``."""
    outputs = tuple(f"{{out:o{k}.nii.gz}}" for k in numbers)
    c = image_math(*args, dim="4", outputs=outputs, **kw)
    CASES.append(replace(c, args=(c.args[0], "{out:o.nii.gz}", *c.args[2:])))


silent = {"outputs": (), "stdout": True}

add(
    "nvols/series",
    "nvols",
    "the number of volumes, which ANTs does not print",
    "nvols",
    SERIES,
    **silent,
)
add(
    "pcasl/nothing",
    "pcasl",
    "an operation whose call is commented out",
    "PCASLQuantifyCBF",
    SERIES,
    **silent,
)

M = "series-mask"
add(f"{M}/mask", M, "a mask of fractions and zeros", "TimeSeriesMask", SERIES, VOLUME_MASK)
add(
    f"{M}/other-size",
    M,
    "a mask of 4 x 4 x 4 voxels: only the voxels they share",
    "TimeSeriesMask",
    SERIES,
    TINY,
)
add(
    f"{M}/no-mask",
    M,
    "no mask: nothing is written, exit 0",
    "TimeSeriesMask",
    SERIES,
    expect="error",
)
add(
    f"{M}/bold",
    M,
    "a real BOLD series in its brain mask",
    "TimeSeriesMask",
    BOLD_4D,
    "{in:openneuro-derivatives/ds000005-fmriprep/sub-01/func/sub-01_task-mixedgamblestask_run-1_space-T1w_desc-brain_mask.nii.gz}",
    tier="standard",
)

A = "series-assemble"
add(
    f"{A}/three",
    A,
    "three volumes, a TR of 2.2 s, from 0.7 s",
    "TimeSeriesAssemble",
    "2.2",
    "0.7",
    HEAD,
    "{gen:head-outliers}",
    MASK,
)
add(f"{A}/one", A, "one volume", "TimeSeriesAssemble", "1", "0", HEAD)
add(
    f"{A}/smaller-second",
    A,
    "a second volume of 4 x 4 x 4 voxels: zeros around it",
    "TimeSeriesAssemble",
    "2",
    "0",
    HEAD,
    TINY,
)
add(
    f"{A}/zero-spacing",
    A,
    "a TR of 0: ITK throws",
    "TimeSeriesAssemble",
    "0",
    "0",
    HEAD,
    HEAD,
    expect="error",
)
add(
    f"{A}/no-volume",
    A,
    "no volume: nothing is written, exit 0",
    "TimeSeriesAssemble",
    "2",
    "0",
    expect="error",
)

D = "series-disassemble"
numbered(
    f"{D}/series", D, "five volumes", "TimeSeriesDisassemble", SERIES, numbers=range(1000, 1005)
)
numbered(
    f"{D}/sagittal",
    D,
    "sagittal volumes: a regular block of the direction",
    "TimeSeriesDisassemble",
    SAGITTAL_4D,
    numbers=(1000, 1001),
)

S = "series-subset"
numbered(
    f"{S}/three-of-five",
    S,
    "volumes 0, 1 and 3 of 5",
    "TimeSeriesSubset",
    SERIES,
    "3",
    numbers=(100, 101, 102),
)
numbered(
    f"{S}/more-than-there-are",
    S,
    "9 of 5: every volume",
    "TimeSeriesSubset",
    SERIES,
    "9",
    numbers=range(100, 105),
)
numbered(
    f"{S}/none",
    S,
    "0 volumes: nothing is written, exit 0",
    "TimeSeriesSubset",
    SERIES,
    "0",
    numbers=(),
    stdout=True,
)

B = "series-subtraction"
add(
    f"{B}/pairs",
    B,
    "five volumes: two pairs, the last volume left out",
    "TimeSeriesSimpleSubtraction",
    SERIES,
)
add(
    f"{B}/mean",
    B,
    "the mean of the pairs, which ANTs divides by 3",
    "TimeSeriesSimpleSubtraction",
    SERIES,
    "1",
)
add(f"{B}/mean-0", B, "a mean flag of 0", "TimeSeriesSimpleSubtraction", SERIES, "0")
add(f"{B}/one-volume", B, "one volume: no pair", "TimeSeriesSimpleSubtraction", ONE, expect="error")

T = "series-split"
numbered(
    f"{T}/five",
    T,
    "five volumes: ANTs aborts for every series",
    "SplitAlternatingTimeSeries",
    SERIES,
    numbers=(0, 1),
    expect="error",
    fix_expect=known.expect_halves,
)
V = "average-over-dimension"
for axis in range(4):
    add(
        f"{V}/axis-{axis}",
        V,
        f"the mean along axis {axis}, which ANTs divides by one too many",
        "AverageOverDimension",
        SERIES,
        str(axis),
        fix_expect=known.expect_mean_along(axis),
    )
add(
    f"{V}/no-axis",
    V,
    "no axis: nothing is written, exit 0",
    "AverageOverDimension",
    SERIES,
    expect="error",
)
add(
    f"{V}/axis-9",
    V,
    "axis 9: the filter throws",
    "AverageOverDimension",
    SERIES,
    "9",
    expect="error",
)
add(
    f"{V}/singular",
    V,
    "the mean of a sagittal series along z: a singular block",
    "AverageOverDimension",
    SAGITTAL_4D,
    "2",
    expect="error",
)
add(f"{V}/3d-input", V, "a 3D image read as one volume", "AverageOverDimension", LARGER, "3")
