# SPDX-License-Identifier: Apache-2.0
"""Small Gaussian classifier atlases (``.gca``) for the suites of FreeSurfer's programs, written as
``specs/freesurfer-io.md`` §132 describes the file: a grid of nodes with each label's intensities, a
finer grid of points with each label's prior, then the atlas volume's geometry.
"""

from __future__ import annotations

import struct
from collections.abc import Callable, Sequence

import numpy as np


def gca(
    labels: Callable[[np.ndarray], Sequence[int]],
    *,
    size: Sequence[int] = (16, 16, 16),
    spacing: tuple[int, int] = (2, 4),
    version: float = 5.0,
    axes: Sequence[Sequence[float]] = ((-1, 0, 0), (0, 0, -1), (0, 1, 0)),
    voxel: Sequence[float] = (1, 1, 1),
    centre: Sequence[float] = (0, 0, 0),
    tags: bool = True,
) -> bytes:
    """An atlas of one input. ``labels`` gives the labels at a place of the atlas volume (their
    priors: one more part for each one before)."""
    fine, coarse = (tuple(max(1, n // s) for n in size) for s in spacing)
    number = ">B" if version == 4.0 else ">i"
    out = struct.pack(">3f", version, *spacing) + struct.pack(">6i", *fine, *coarse)
    out += struct.pack(">2i", 1, 1)
    for at in np.ndindex(*coarse):
        here = labels(np.array(at) * spacing[1])
        out += struct.pack(">2i", len(here), 10 * len(here))
        for n in here:
            out += struct.pack(number, n) + struct.pack(">2f", 50.0 + n % 100, 25.0)
    for at in np.ndindex(*fine):
        here = labels(np.array(at) * spacing[0])
        out += struct.pack(">2i", len(here), 10 * len(here))
        parts = np.arange(1, len(here) + 1) / max(1, len(here) * (len(here) + 1) / 2)
        for n, part in zip(here, parts, strict=True):
            out += struct.pack(number, n) + struct.pack(">f", part)
    if tags:
        cosines = [v for axis in axes for v in axis]
        out += struct.pack(">2i", 0xAB2C, 3) + struct.pack(">12f", *cosines, *centre)
        out += struct.pack(">3i", *size) + struct.pack(">3f", *voxel)
    return out
